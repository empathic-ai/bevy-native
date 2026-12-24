//! Prints a world's UI as HTML, for pages a server renders before the app loads.
//! It uses the same [`crate::element`] rules as the web renderer, so a printed
//! element carries the tag, attributes, inline style and text the browser would.
use std::collections::BTreeMap;

use bevy::prelude::*;
use flux::prelude::*;

use crate::element::{ElementSpec, base_element, list_style};

/// The element an entity draws, with its list layout merged over its base
/// style (the web renderer runs the list pass after the base pass).
pub fn element_for(world: &World, entity: Entity) -> Option<ElementSpec> {
    let control = world.get::<Control>(entity)?;
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    let parent_container = !control.ignore_layout && parent.is_some_and(|parent| world.get::<Container>(parent).is_some());
    let vlist = world.get::<VList>(entity);
    let hlist = world.get::<HList>(entity);
    let mut spec = base_element(
        control,
        world.get::<Transform>(entity),
        parent.is_some(),
        parent_container,
        world.get::<VScroll>(entity).is_some(),
        world.get::<BackgroundColor>(entity),
        world.get::<ImageRect>(entity),
        world.get::<TextLabel>(entity),
        world.get::<InputField>(entity),
        world.get::<Shadow>(entity).is_some(),
        world.get::<flux::prelude::Button>(entity).is_some(),
        world.get::<Name>(entity),
        vlist.is_some() || hlist.is_some(),
        world.get::<CutoutOverlay>(entity).is_some(),
    );
    if world.get::<Container>(entity).is_some() {
        spec.style.extend(list_style(vlist, hlist, world.get::<GridList>(entity).is_some()));
    }
    if let Some(class) = world.get::<StyleClass>(entity) {
        spec.attributes.insert("class".into(), class.names.clone());
    }
    Some(spec)
}

/// Every top-level element (a control without a parent) and its descendants,
/// in the order the app creates them.
pub fn render_html(world: &mut World) -> String {
    let mut roots: Vec<Entity> = world
        .query_filtered::<Entity, (With<Control>, Without<ChildOf>)>()
        .iter(world)
        .collect();
    roots.sort_by_key(|entity| entity.index());
    let mut out = String::new();
    for root in roots {
        render_entity(world, root, &mut out);
    }
    out
}

/// One element and its descendants. Entities without a `Control` draw nothing.
pub fn render_entity(world: &World, entity: Entity, out: &mut String) {
    let Some(spec) = element_for(world, entity) else { return };
    let trusted = world.get::<TrustedMarkup>(entity).is_some();

    out.push('<');
    out.push_str(&spec.tag);
    let mut attributes: BTreeMap<&str, &str> = spec.attributes.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let style: BTreeMap<&String, &String> = spec.style.iter().collect();
    let style = style.into_iter().map(|(key, value)| format!("{key}: {value}; ")).collect::<String>();
    attributes.insert("style", &style);
    let value = (spec.tag == "input").then(|| spec.text.clone().unwrap_or_default());
    if let Some(value) = &value {
        attributes.insert("value", value);
    }
    for (key, value) in attributes {
        out.push(' ');
        out.push_str(key);
        out.push_str("=\"");
        escape(value, true, out);
        out.push('"');
    }
    out.push('>');
    if spec.tag == "input" {
        return; // A void element: no children, no closing tag.
    }

    if let Some(text) = &spec.text {
        if trusted { out.push_str(text) } else { escape(text, false, out) }
    }
    if let Some(children) = world.get::<Children>(entity) {
        for child in children.iter() {
            render_entity(world, child, out);
        }
    }
    out.push_str("</");
    out.push_str(&spec.tag);
    out.push('>');
}

fn escape(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

/// Escaped markup for a label in which plain web addresses open in a new tab,
/// for use with [`TrustedMarkup`]. `None` when the text has no address, so
/// that the label can stay plain.
pub fn link_addresses(text: &str) -> Option<String> {
    let (mut out, mut rest, mut before, mut any) = (String::new(), text, None::<char>, false);
    while let Some(at) = rest.find("http") {
        let (words, from) = rest.split_at(at);
        escape(words, false, &mut out);
        before = words.chars().last().or(before);
        let address = if before.is_some_and(char::is_alphanumeric) { None } else { address(from) };
        let Some(address) = address else {
            out.push_str("http");
            (before, rest) = (Some('p'), &from[4..]);
            continue;
        };
        any = true;
        out.push_str("<a href=\"");
        escape(address, true, &mut out);
        out.push_str("\" target=\"_blank\" rel=\"noopener noreferrer\">");
        // The site stays readable however long the address is.
        let shown = address.split_once("://").map_or(address, |(_, shown)| shown);
        let shown = shown.strip_prefix("www.").unwrap_or(shown).trim_end_matches('/');
        let site = shown.find(['/', '?', '#']).map_or(shown.len(), |end| shown[..end].chars().count());
        let most = site.max(40);
        escape(&shown.chars().take(most).collect::<String>(), false, &mut out);
        if shown.chars().count() > most { out.push('\u{2026}'); }
        out.push_str("</a>");
        (before, rest) = (address.chars().last(), &from[address.len()..]);
    }
    escape(rest, false, &mut out);
    any.then_some(out)
}

/// The web address that `text` begins with, without what ends the sentence.
fn address(text: &str) -> Option<&str> {
    let start = ["https://", "http://"].into_iter().find(|start| text.starts_with(start))?.len();
    // Invisible characters could make an address look like another one.
    let ends = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '`' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let mut address = &text[..text.find(ends).unwrap_or(text.len())];
    while let Some(last) = address.chars().last() {
        let extra = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | ']' | '}' | '\u{2019}' | '\u{201d}' | '\u{2026}' => true,
            // `(see https://example.com/a)`, but `/wiki/Crow_(bird)`.
            ')' => address.matches(')').count() > address.matches('(').count(),
            _ => false,
        };
        if !extra { break; }
        address = &address[..address.len() - last.len_utf8()];
    }
    let site = address.get(start..)?.split(['/', '?', '#']).next()?;
    // `https://bank.com@example.com` opens example.com.
    (!site.contains(['@', '\\']) && site.contains('.') && !site.starts_with('.')).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_open_and_everything_else_is_escaped() {
        let a = |href: &str, shown: &str| format!("<a href=\"{href}\" target=\"_blank\" rel=\"noopener noreferrer\">{shown}</a>");
        let linked = |text: &str| link_addresses(text).unwrap();
        assert_eq!(link_addresses("no address, <b>, http and https:// here"), None);
        assert_eq!(linked("Look: https://www.example.com/a?b=1&c=2. <b>"), format!("Look: {}. &lt;b&gt;", a("https://www.example.com/a?b=1&amp;c=2", "example.com/a?b=1&amp;c=2")));
        assert_eq!(linked("(http://example.com/a) https://en.example.org/wiki/Crow_(bird)"),
            format!("({}) {}", a("http://example.com/a", "example.com/a"), a("https://en.example.org/wiki/Crow_(bird)", "en.example.org/wiki/Crow_(bird)")));
        assert_eq!(linked("[Tickets](https://example.com/)"), format!("[Tickets]({})", a("https://example.com/", "example.com")));
        // Nothing gets out of the attribute.
        let sly = linked("https://example.com/\"onclick=alert(1)");
        assert!(sly.starts_with(&a("https://example.com/", "example.com")) && sly.ends_with("</a>\"onclick=alert(1)"), "{sly}");
        for not in ["https://bank.com@example.com/", "javascript:alert(1)", "xhttps://example.com", "https://localhost", "https://\u{202e}moc.example"] { assert_eq!(link_addresses(not), None, "{not}"); }
        let long = linked(&format!("https://example.com/{}", "\u{e9}".repeat(80)));
        assert!(long.contains(&format!(">example.com/{}\u{2026}</a>", "\u{e9}".repeat(28))), "{long}");
    }

    fn label(world: &mut World, parent: Entity, text: &str) -> Entity {
        world.spawn((Control::default(), TextLabel { text: text.into(), ..default() }, ChildOf(parent))).id()
    }

    #[test]
    fn prints_nested_elements_with_their_styles() {
        let mut world = World::new();
        let list = world.spawn((Control::default(), Container::default(), VList::default(), StyleClass { names: "hs-card".into() })).id();
        label(&mut world, list, "Hello");
        let html = render_html(&mut world);

        assert!(html.starts_with("<div class=\"hs-card\" style=\""), "{html}");
        assert!(html.contains("display: flex; "), "{html}");
        assert!(html.contains("flex-direction: column; "), "{html}");
        // The label sits in its parent's layout and keeps its own text.
        assert!(html.contains("<p style=\""), "{html}");
        assert!(html.contains("position: relative; "), "{html}");
        assert!(html.contains(">Hello</p></div>"), "{html}");
    }

    #[test]
    fn record_text_is_escaped_and_only_trusted_markup_is_not() {
        let mut world = World::new();
        let root = world.spawn((Control::default(), Container::default())).id();
        label(&mut world, root, r#"<img src=x onerror="alert(1)"> & more"#);
        let link = label(&mut world, root, r#"or <a href="sign_up">sign up</a>"#);
        world.entity_mut(link).insert(TrustedMarkup);
        let html = render_html(&mut world);

        assert!(html.contains("&lt;img src=x onerror=\"alert(1)\"&gt; &amp; more"), "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(html.contains(r#"or <a href="sign_up">sign up</a>"#), "{html}");
    }

    #[test]
    fn fields_print_their_value_and_attributes_are_escaped() {
        let mut world = World::new();
        let root = world.spawn((Control::default(), Container::default())).id();
        world.spawn((
            Control::default(),
            InputField { text: r#"say "hi""#.into(), placeholder: "Name".into(), ..default() },
            ChildOf(root),
        ));
        let html = render_html(&mut world);

        assert!(html.contains(r#"value="say &quot;hi&quot;""#), "{html}");
        assert!(html.contains(r#"placeholder="Name""#), "{html}");
        assert!(!html.contains("</input>"), "{html}");
    }

    #[test]
    fn hidden_elements_print_with_display_none() {
        let mut world = World::new();
        world.spawn(Control { is_visible: false, ..default() });
        assert!(render_html(&mut world).contains("display: none; "));
    }
}
