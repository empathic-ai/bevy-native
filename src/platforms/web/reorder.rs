//! Pointer and keyboard handling for Flux `ReorderList`s. The list's element
//! listens for its rows; a finished move changes the DOM order right away and
//! is handed to [`process_reorders`], which updates the ECS side.

use bevy::prelude::*;
use flux::prelude::*;
use std::cell::{Cell, RefCell};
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
/// How long a finger rests on a row without a handle before it drags the
/// row, in milliseconds, and how far it may move meanwhile. A finger that
/// moves sooner scrolls.
const HOLD_MS: i32 = 350;
const HOLD_SLOP: f64 = 8.0;
/// Near an end of a row of items that scrolls, a drag scrolls it: from how
/// far, and by how much each time.
const EDGE: f64 = 36.0;
const EDGE_STEP: f64 = 7.0;
const EDGE_MS: i32 = 16;

thread_local! {
    /// Finished moves: list, from, to.
    static MOVES: RefCell<Vec<(Entity, usize, usize)>> = const { RefCell::new(Vec::new()) };
    /// The list a row of which is held, and until when a dropped row glides.
    static HELD: RefCell<Option<Element>> = const { RefCell::new(None) };
    static LANDS: Cell<f64> = const { Cell::new(f64::MIN) };
}

/// Whether a row is held or still glides into place. Drawing its list again
/// now would take it out of the person's hand: an app can wait until this is
/// over, for example with `.run_if(not(is_reordering))`.
pub fn is_reordering() -> bool {
    js_sys::Date::now() < LANDS.get() || HELD.with(|held| held.borrow().as_ref().is_some_and(|list| list.is_connected()))
}

fn hold(list: &Element) { HELD.with(|held| *held.borrow_mut() = Some(list.clone())); }
fn let_go() { HELD.with(|held| *held.borrow_mut() = None); }

struct Drag {
    pointer: i32,
    /// Whether the items stand side by side instead of below each other.
    across: bool,
    /// Where the pointer went down and where it is, along the list.
    start: f64, now: f64,
    /// How far the list was scrolled when the pointer went down.
    scrolled: f64,
    moving: bool,
    /// The timer of a finger that rests on a row.
    resting: Option<i32>,
    /// The timer that scrolls the list near its ends.
    scrolling: Option<i32>,
    from: usize, to: usize, items: Vec<HtmlElement>, rows: Vec<(f64, f64)>,
}

fn is_across(list: &Element) -> bool {
    web_sys::window().and_then(|window| window.get_computed_style(list).ok().flatten()).and_then(|style| style.get_property_value("flex-direction").ok()).is_some_and(|direction| direction == "row")
}

/// Where a pointer is, along the list.
fn along(event: &PointerEvent, across: bool) -> f64 { (if across { event.client_x() } else { event.client_y() }) as f64 }

fn stop_timer(timer: &mut Option<i32>) {
    if let (Some(timer), Some(window)) = (timer.take(), web_sys::window()) { window.clear_interval_with_handle(timer); }
}

/// The row at `drag.from` lifts off.
fn lift(list: &Element, drag: &mut Drag) {
    let _ = list.set_pointer_capture(drag.pointer);
    hold(list);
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

/// Put the dragged row under the pointer, and the others out of its way.
fn follow(list: &Element, drag: &mut Drag) {
    let scrolled = if drag.across { list.scroll_left() as f64 - drag.scrolled } else { 0.0 };
    let delta = drag.now - drag.start + scrolled;
    drag.to = drop_index(&drag.rows, drag.from, delta);
    let axis = if drag.across { "X" } else { "Y" };
    for (index, item) in drag.items.iter().enumerate() {
        let offset = if index == drag.from { delta } else { shift(&drag.rows, index, drag.from, drag.to) };
        // Over the stylesheet: rows may have !important press effects.
        let _ = item.style().set_property_with_priority("transform", &format!("translate{axis}({offset}px)"), "important");
    }
}

/// Scroll the list a little if the pointer was moved near one of its ends. An
/// item picked up there waits for the pointer to go further that way.
fn scroll_at_edge(list: &Element, drag: &mut Drag) {
    let rect = list.get_bounding_client_rect();
    let moved = drag.now - drag.start;
    let step = if drag.now < rect.left() + EDGE && moved < -THRESHOLD { -EDGE_STEP } else if drag.now > rect.right() - EDGE && moved > THRESHOLD { EDGE_STEP } else { return };
    let most = (list.scroll_width() - list.client_width()) as f64;
    let (from, to) = (list.scroll_left() as f64, (list.scroll_left() as f64 + step).clamp(0.0, most.max(0.0)));
    if from != to { list.set_scroll_left(to as _); follow(list, drag); }
}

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

fn settle(drag: &mut Drag) {
    let_go();
    stop_timer(&mut drag.resting);
    stop_timer(&mut drag.scrolling);
    for item in &drag.items {
        for property in ["transform", "transition", "z-index", "position"] { let _ = item.style().remove_property(property); }
        let _ = item.remove_attribute(DRAGGING);
    }
}

/// Milliseconds a dropped row takes to reach its place.
const SETTLE_MS: f64 = 160.0;

fn starts(items: &[HtmlElement], across: bool) -> Vec<f64> { items.iter().map(|item| { let rect = item.get_bounding_client_rect(); if across { rect.left() } else { rect.top() } }).collect() }

/// Move each row from where it was seen (`before`) to where it is now, so a
/// dropped row glides into place instead of jumping.
fn glide(items: &[HtmlElement], before: &[f64], across: bool) {
    let still = web_sys::window().and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok().flatten()).is_some_and(|query| query.matches());
    if still { return; }
    let mut glides = false;
    for ((item, before), now) in items.iter().zip(before).zip(starts(items, across)) {
        if (before - now).abs() < 1.0 { continue; }
        glides = true;
        let frame = |offset: f64| {
            let frame = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&frame, &"transform".into(), &format!("translate{}({offset}px)", if across { "X" } else { "Y" }).into());
            frame
        };
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"duration".into(), &SETTLE_MS.into());
        let _ = js_sys::Reflect::set(&options, &"easing".into(), &"ease-out".into());
        let Some(animate) = js_sys::Reflect::get(item, &"animate".into()).ok().and_then(|animate| animate.dyn_into::<js_sys::Function>().ok()) else { return };
        let _ = animate.call2(item, &js_sys::Array::of2(&frame(before - now), &frame(0.0)), &options);
    }
    // It starts with the next frame.
    if glides { LANDS.set(js_sys::Date::now() + SETTLE_MS + 40.0); }
}

fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(element: &Element, name: &str, handler: impl FnMut(E) + 'static) {
    let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(E)>);
    let _ = element.add_event_listener_with_callback(name, closure.as_ref().unchecked_ref());
    closure.forget();
}

/// Listen where the event can be stopped: in time to keep a finger from
/// scrolling, and with `first`, before what's inside hears of it.
fn listen_with(element: &Element, name: &str, first: bool, handler: impl FnMut(Event) + 'static) {
    let closure = Closure::wrap(Box::new(handler) as Box<dyn FnMut(Event)>);
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"passive".into(), &false.into());
    let _ = js_sys::Reflect::set(&options, &"capture".into(), &first.into());
    if let Some(add) = js_sys::Reflect::get(element, &"addEventListener".into()).ok().and_then(|add| add.dyn_into::<js_sys::Function>().ok()) {
        let _ = add.call3(element, &name.into(), closure.as_ref(), &options);
    }
    closure.forget();
}

fn every(tick: &js_sys::Function, milliseconds: i32) -> Option<i32> {
    web_sys::window()?.set_interval_with_callback_and_timeout_and_arguments_0(tick, milliseconds).ok()
}

fn is_button(item: &Element) -> bool { item.tag_name().eq_ignore_ascii_case("button") || item.get_attribute("role").as_deref() == Some("button") }

fn attach(list: &Element, entity: Entity) {
    let drag: Rc<RefCell<Option<Drag>>> = default();

    // Each of these lives as long as the list's listeners.
    let (element, state) = (list.clone(), drag.clone());
    let at_edge = Closure::<dyn FnMut()>::new(move || if let Some(drag) = state.borrow_mut().as_mut().filter(|drag| drag.moving) { scroll_at_edge(&element, drag); });
    let at_edge: js_sys::Function = at_edge.into_js_value().unchecked_into();
    let (element, state, edge) = (list.clone(), drag.clone(), at_edge.clone());
    let rested = Closure::<dyn FnMut()>::new(move || {
        let mut state = state.borrow_mut();
        let Some(drag) = state.as_mut() else { return };
        stop_timer(&mut drag.resting);
        if drag.moving { return; }
        lift(&element, drag);
        if drag.across { drag.scrolling = every(&edge, EDGE_MS); }
        follow(&element, drag);
    });

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointerdown", move |event: PointerEvent| {
        // A press that never became a drag may have ended somewhere else.
        if event.button() != 0 || state.borrow().as_ref().is_some_and(|drag| drag.moving) { return; }
        let Some((item, target)) = row_at(&element, &event) else { return };
        // A finger scrolls the page, except on the handle. A row without
        // one is dragged once the finger has rested on it.
        let on_handle = matches!(target.closest(&format!("[{HANDLE}]")), Ok(Some(_)));
        let rests = event.pointer_type() != "mouse" && !on_handle;
        if rests && matches!(item.query_selector(&format!("[{HANDLE}]")), Ok(Some(_))) { return; }
        let items = items(&element);
        let Some(from) = items.iter().position(|other| *other == item) else { return };
        let across = is_across(&element);
        let rows = items.iter().map(|item| { let rect = item.get_bounding_client_rect(); if across { (rect.left(), rect.width()) } else { (rect.top(), rect.height()) } }).collect();
        let resting = if rests { web_sys::window().and_then(|window| window.set_interval_with_callback_and_timeout_and_arguments_0(rested.as_ref().unchecked_ref(), HOLD_MS).ok()) } else { None };
        let start = along(&event, across);
        if let Some(mut old) = state.borrow_mut().take() { settle(&mut old); }
        if rests { hold(&element); }
        *state.borrow_mut() = Some(Drag { pointer: event.pointer_id(), across, start, now: start, scrolled: element.scroll_left() as f64, moving: false, resting, scrolling: None, from, to: from, items, rows });
    });

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointermove", move |event: PointerEvent| {
        let mut state = state.borrow_mut();
        let Some(drag) = state.as_mut().filter(|drag| drag.pointer == event.pointer_id()) else { return };
        drag.now = along(&event, drag.across);
        if !drag.moving {
            let moved = (drag.now - drag.start).abs();
            if drag.resting.is_some() {
                if moved > HOLD_SLOP { stop_timer(&mut drag.resting); let_go(); *state = None; }
                return;
            }
            if moved < THRESHOLD { return; }
            // Until now, a press on a button in the row is the button's.
            if event.buttons() == 0 { *state = None; return; }
            lift(&element, drag);
            if drag.across { drag.scrolling = every(&at_edge, EDGE_MS); }
        }
        event.prevent_default();
        follow(&element, drag);
    });

    // While a finger drags a row, it doesn't scroll, open a menu or press.
    let state = drag.clone();
    let hold_still = move |event: Event| if state.borrow().as_ref().is_some_and(|drag| drag.moving) { event.prevent_default(); };
    listen_with(list, "touchmove", false, hold_still.clone());
    listen_with(list, "contextmenu", false, hold_still);
    let dropped: Rc<Cell<f64>> = Rc::new(Cell::new(f64::MIN));
    let last = dropped.clone();
    listen_with(list, "click", true, move |event: Event| if js_sys::Date::now() - last.get() < 250.0 { event.prevent_default(); event.stop_propagation(); });

    let (element, state) = (list.clone(), drag.clone());
    listen(list, "pointerup", move |event: PointerEvent| {
        if !state.borrow().as_ref().is_some_and(|drag| drag.pointer == event.pointer_id()) { return; }
        let Some(mut drag) = state.borrow_mut().take() else { return };
        if drag.moving { dropped.set(js_sys::Date::now()); }
        let seen = starts(&drag.items, drag.across);
        settle(&mut drag);
        // The list may have been rebuilt under the pointer.
        if drag.moving && drag.to != drag.from && items(&element) == drag.items { move_row(&element, entity, &drag.items, drag.from, drag.to); }
        glide(&drag.items, &seen, drag.across);
    });

    listen(list, "pointercancel", move |event: PointerEvent| {
        if !drag.borrow().as_ref().is_some_and(|drag| drag.pointer == event.pointer_id()) { return; }
        if let Some(mut drag) = drag.borrow_mut().take() { let seen = starts(&drag.items, drag.across); settle(&mut drag); glide(&drag.items, &seen, drag.across); }
    });

    let element = list.clone();
    listen(list, "keydown", move |event: KeyboardEvent| {
        let step = match (event.key().as_str(), is_across(&element)) { ("ArrowUp", false) | ("ArrowLeft", true) => -1, ("ArrowDown", false) | ("ArrowRight", true) => 1, _ => return };
        // Only with the row itself focused, not a control inside it.
        let Some((item, target)) = row_at(&element, &event) else { return };
        // A button keeps its plain arrow keys.
        if target != *item || is_button(&item) && !event.shift_key() { return; }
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
        } else if let Some(label) = label && is_button(&element) {
            // It stays the button it is, with its own name.
            let _ = element.set_attribute(ITEM, "");
            let _ = element.set_attribute("aria-keyshortcuts", "Shift+ArrowLeft Shift+ArrowRight");
            let _ = element.set_attribute("aria-description", &format!("Drag {label} to move it, or hold Shift and use the arrow keys."));
            style("user-select", "none");
            style("-webkit-touch-callout", "none");
            if let Some(list) = element.parent_element() { let _ = list.set_attribute("role", "group"); }
        } else if let Some(label) = label {
            for (name, value) in [(ITEM, ""), ("tabindex", "0"), ("role", "listitem"), ("aria-roledescription", "movable item"), ("aria-keyshortcuts", "ArrowUp ArrowDown")] {
                let _ = element.set_attribute(name, value);
            }
            let _ = element.set_attribute("aria-label", &format!("{label}. Use the up and down arrow keys to move it."));
            style("cursor", "grab");
            style("user-select", "none");
        } else {
            if element.get_attribute("role").is_none() { let _ = element.set_attribute("role", "list"); }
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
