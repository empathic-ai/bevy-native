//! Pointer and keyboard handling for Flux `ReorderList`s. The list's element
//! listens for its rows; a finished move changes the DOM order right away and
//! is handed to [`process_reorders`], which updates the ECS side.

use bevy::prelude::*;
use flux::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, Node, PointerEvent, js_sys};

use super::get_element;
use crate::reorder::{drop_index, moved, shift};

const ITEM: &str = "data-reorder-item";
const HANDLE: &str = "data-reorder-handle";
/// Set on the row being dragged, for the app's stylesheet.
const DRAGGING: &str = "data-reorder-dragging";
/// Pixels the pointer moves before a press becomes a drag.
const THRESHOLD: f64 = 4.0;

thread_local! {
    /// Finished moves: list, from, to.
    static MOVES: RefCell<Vec<(Entity, usize, usize)>> = const { RefCell::new(Vec::new()) };
}

struct Drag { pointer: i32, start: f64, moving: bool, from: usize, to: usize, items: Vec<HtmlElement>, rows: Vec<(f64, f64)> }

/// The list's row elements, in order.
fn items(list: &Element) -> Vec<HtmlElement> {
    let children = list.children();
    (0..children.length()).filter_map(|index| children.item(index)?.dyn_into::<HtmlElement>().ok())
        .filter(|child| child.has_attribute(ITEM)).collect()
}

/// The row of `list` that `event` happened in, and the element it hit.
fn row_at(list: &Element, event: &Event) -> Option<(HtmlElement, Element)> {
    let target = event.target()?.dyn_into::<Element>().ok()?;
    let item = target.closest(&format!("[{ITEM}]")).ok()??.dyn_into::<HtmlElement>().ok()?;
    (item.parent_element().as_ref() == Some(list)).then_some((item, target))
}

fn move_row(list: &Element, entity: Entity, items: &[HtmlElement], from: usize, to: usize) {
    let before: Option<Node> = if to > from { items[to].next_sibling() } else { Some(items[to].clone().into()) };
    let _ = list.insert_before(&items[from], before.as_ref());
    MOVES.with(|moves| moves.borrow_mut().push((entity, from, to)));
}

fn settle(drag: &Drag) {
    for item in &drag.items {
        for property in ["transform", "transition", "z-index", "position"] { let _ = item.style().remove_property(property); }
        let _ = item.remove_attribute(DRAGGING);
    }
}

/// Milliseconds a dropped row takes to reach its place.
const SETTLE_MS: f64 = 160.0;

fn tops(items: &[HtmlElement]) -> Vec<f64> { items.iter().map(|item| item.get_bounding_client_rect().top()).collect() }

/// Move each row from where it was seen (`before`) to where it is now, so a
/// dropped row glides into place instead of jumping.
fn glide(items: &[HtmlElement], before: &[f64]) {
    let still = web_sys::window().and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|query| query.matches());
    if still { return; }
    for ((item, before), now) in items.iter().zip(before).zip(tops(items)) {
        if (before - now).abs() < 1.0 { continue; }
        let frame = |offset: f64| {
            let frame = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&frame, &"transform".into(), &format!("translateY({offset}px)").into());
            frame
        };
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"duration".into(), &SETTLE_MS.into());
        let _ = js_sys::Reflect::set(&options, &"easing".into(), &"ease-out".into());
        let Some(animate) = js_sys::Reflect::get(item, &"animate".into()).ok().and_then(|animate| animate.dyn_into::<js_sys::Function>().ok()) else { return };
        let _ = animate.call2(item, &js_sys::Array::of2(&frame(before - now), &frame(0.0)), &options);
    }
}

fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(element: &Element, name: &str, handler: impl FnMut(E) + 'static) {
    let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(E)>);
    let _ = element.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    closure.forget();
}

fn attach(list: &Element, entity: Entity) {
    let drag: Rc<RefCell<Option<Drag>>> = default();

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointerdown", move |event: PointerEvent| {
        // A press that never became a drag may have ended somewhere else.
        if event.button() != 0 || state.borrow().as_ref().is_some_and(|drag| drag.moving) { return; }
        let Some((item, target)) = row_at(&element, &event) else { return };
        // A finger scrolls the page, except on the handle.
        if event.pointer_type() != "mouse" && !matches!(target.closest(&format!("[{HANDLE}]")), Ok(Some(_))) { return; }
        let items = items(&element);
        let Some(from) = items.iter().position(|other| *other == item) else { return };
        let rows = items.iter().map(|item| { let rect = item.get_bounding_client_rect(); (rect.top(), rect.height()) }).collect();
        *state.borrow_mut() = Some(Drag { pointer: event.pointer_id(), start: event.client_y() as f64, moving: false, from, to: from, items, rows });
    });

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointermove", move |event: PointerEvent| {
        let mut state = state.borrow_mut();
        let Some(drag) = state.as_mut().filter(|drag| drag.pointer == event.pointer_id()) else { return };
        let delta = event.client_y() as f64 - drag.start;
        if !drag.moving {
            if delta.abs() < THRESHOLD { return; }
            // Until now, a press on a button in the row is the button's.
            if event.buttons() == 0 { *state = None; return; }
            let _ = element.set_pointer_capture(event.pointer_id());
            drag.moving = true;
            for (index, item) in drag.items.iter().enumerate() {
                let dragged = index == drag.from;
                let _ = item.style().set_property("transition", if dragged { "none" } else { "transform 150ms ease" });
                if dragged {
                    let _ = item.set_attribute(DRAGGING, "");
                    let _ = item.style().set_property("position", "relative");
                    let _ = item.style().set_property("z-index", "2");
                }
            }
        }
        event.prevent_default();
        drag.to = drop_index(&drag.rows, drag.from, delta);
        for (index, item) in drag.items.iter().enumerate() {
            let offset = if index == drag.from { delta } else { shift(&drag.rows, index, drag.from, drag.to) };
            // Over the stylesheet: rows may have !important press effects.
            let _ = item.style().set_property_with_priority("transform", &format!("translateY({offset}px)"), "important");
        }
    });

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointerup", move |event: PointerEvent| {
        if !state.borrow().as_ref().is_some_and(|drag| drag.pointer == event.pointer_id()) { return; }
        let Some(drag) = state.borrow_mut().take() else { return };
        let seen = tops(&drag.items);
        settle(&drag);
        // The list may have been rebuilt under the pointer.
        if drag.moving && drag.to != drag.from && items(&element) == drag.items { move_row(&element, entity, &drag.items, drag.from, drag.to); }
        glide(&drag.items, &seen);
    });

    listen(list, "pointercancel", move |event: PointerEvent| {
        if !drag.borrow().as_ref().is_some_and(|drag| drag.pointer == event.pointer_id()) { return; }
        if let Some(drag) = drag.borrow_mut().take() { let seen = tops(&drag.items); settle(&drag); glide(&drag.items, &seen); }
    });

    let element = list.clone();
    listen(list, "keydown", move |event: KeyboardEvent| {
        let step = match event.key().as_str() { "ArrowUp" => -1, "ArrowDown" => 1, _ => return };
        // Only with the row itself focused, not a control inside it.
        let Some((item, target)) = row_at(&element, &event) else { return };
        if target != *item { return; }
        event.prevent_default();
        let items = items(&element);
        let Some(from) = items.iter().position(|other| *other == item) else { return };
        let Some(to) = from.checked_add_signed(step).filter(|to| *to < items.len()) else { return };
        move_row(&element, entity, &items, from, to);
        // Moving an element in the page drops its focus.
        let _ = item.focus();
    });
}

/// Set up new lists, rows and handles once their elements exist (a frame or
/// more after their entities).
pub fn attach_reorder_lists(
    lists: Query<Entity, Added<ReorderList>>, items: Query<(Entity, &ReorderItem), Added<ReorderItem>>, handles: Query<Entity, Added<ReorderHandle>>,
    mut pending: Local<Vec<(Entity, Option<String>, bool)>>, live: Query<(), Or<(With<ReorderList>, With<ReorderItem>, With<ReorderHandle>)>>,
) {
    pending.extend(lists.iter().map(|entity| (entity, None, false)));
    pending.extend(items.iter().map(|(entity, item)| (entity, Some(item.label.clone()), false)));
    pending.extend(handles.iter().map(|entity| (entity, None, true)));
    pending.retain(|(entity, label, handle)| {
        if !live.contains(*entity) { return false; }
        let Some(element) = get_element(*entity) else { return true };
        let style = |name: &str, value: &str| if let Some(element) = element.dyn_ref::<HtmlElement>() { let _ = element.style().set_property(name, value); };
        if *handle {
            let _ = element.set_attribute(HANDLE, "");
            style("touch-action", "none");
        } else if let Some(label) = label {
            for (name, value) in [(ITEM, ""), ("tabindex", "0"), ("role", "listitem"), ("aria-roledescription", "movable item"), ("aria-keyshortcuts", "ArrowUp ArrowDown")] {
                let _ = element.set_attribute(name, value);
            }
            let _ = element.set_attribute("aria-label", &format!("{label}. Use the up and down arrow keys to move it."));
            style("cursor", "grab");
            style("user-select", "none");
        } else {
            let _ = element.set_attribute("role", "list");
            attach(&element, *entity);
        }
        false
    });
}

/// Give each finished move to the ECS: the list's children change places and
/// [`Reordered`] is triggered on it.
pub fn process_reorders(mut commands: Commands, mut lists: Query<&mut Children, With<ReorderList>>, items: Query<(), With<ReorderItem>>) {
    for (list, from, to) in MOVES.with(|moves| moves.take()) {
        let Ok(mut children) = lists.get_mut(list) else { continue };
        let order = moved(&children, |child| items.contains(*child), from, to);
        let Some(item) = order.iter().copied().filter(|child| items.contains(*child)).nth(to) else { continue };
        children.sort_by_key(|child| order.iter().position(|other| other == child));
        commands.trigger(Reordered { entity: list, item, from, to });
    }
}
