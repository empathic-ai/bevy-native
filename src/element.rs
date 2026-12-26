//! What each element is, computed from its components without touching a page:
//! the web renderer applies it to the DOM, and [`crate::html`] prints it as HTML
//! for server-rendered pages, so the styling rules exist once.
use std::collections::HashMap;

use base64::{Engine as _, engine::general_purpose};
use bevy::prelude::*;
use flux::prelude::*;

/// One element: tag, attributes, inline style and its text (a label's or a field's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementSpec {
    pub tag: String,
    pub attributes: HashMap<String, String>,
    pub style: HashMap<String, String>,
    pub text: Option<String>,
}

pub fn get_css_string(color: Color) -> String {
    let r = color.to_srgba().red * 255.0;
    let g = color.to_srgba().green * 255.0;
    let b = color.to_srgba().blue * 255.0;
    format!("rgb({r}, {g}, {b})")
}

/// Computes an element from its components: tag, attributes, inline style and
/// label or field text. The web renderer applies it to the DOM; `html` prints it.
/// `parent_container` is whether the parent lays this element out (a container,
/// unless the element ignores layout); `has_parent` whether it has a parent.
pub fn base_element(
    control: &Control,
    transform: Option<&Transform>,
    has_parent: bool,
    is_parent_container: bool,
    vscroll: bool,
    background_color: Option<&BackgroundColor>,
    image_rect: Option<&ImageRect>,
    BLabel: Option<&TextLabel>,
    input_field: Option<&InputField>,
    shadow: bool,
    button: bool,
    name: Option<&Name>,
    own_list: bool,
    cutout: bool,
) -> ElementSpec {
    let mut tag_name = "div".to_string();
    let mut attribute_dictionary = HashMap::<String, String>::new();
    let mut style_dictionary = HashMap::<String, String>::new();
    let mut transform_dictionary = HashMap::<String, String>::new();

    let mut text_content = "".to_string();
    let mut use_pointer = false;


    if let Some(name) = name.as_ref() {
        attribute_dictionary.insert("name".to_string(), name.to_string());
    }

    if let Some(transform) = transform.as_ref() {
        let angle_z = (transform.rotation.to_euler(EulerRot::XYZ).2 * 180.0);
        //info!("Angle Z: {}", angle_z);
        transform_dictionary.insert("rotateZ".to_string(), format!("({}deg);", angle_z));

        let scale = transform.scale;
        transform_dictionary
            .insert("scale".to_string(), format!("({}, {})", scale.x, scale.y));
    }

    if let Some(z_index) = control.z_index {
        style_dictionary.insert("z-index".to_string(), z_index.to_string());
    }

    if control.use_blur {
        style_dictionary.insert("backdrop-filter".to_string(), "blur(5px)".to_string());
    }

    style_dictionary.insert("background".to_string(), "none".to_string());
    if control.is_overflow {
        style_dictionary.insert("overflow".to_string(), "unset".to_string());
    } else {
        style_dictionary.insert("overflow".to_string(), "auto".to_string());
    }

    if vscroll {
        style_dictionary.insert("overflow-y".to_string(), "auto".to_string());
        use_pointer = true;
    }

    if let Some(input_field) = input_field.as_ref() {
        if input_field.multiline {
            tag_name = "textarea".to_string();
            attribute_dictionary.insert("rows".to_string(), "4".to_string());
            style_dictionary.insert("resize".to_string(), "vertical".to_string());
            style_dictionary.insert("font-family".to_string(), "inherit".to_string());
        } else {
            tag_name = "input".to_string();
            // What Enter is called on a phone's keyboard.
            attribute_dictionary.insert("enterkeyhint".to_string(), "send".to_string());
        }
        style_dictionary.insert("background".to_string(), "none".to_string());
        style_dictionary.insert(
            "font-size".to_string(),
            input_field.font_size.to_string() + "px",
        );

        attribute_dictionary.insert("name".to_string(), "0".to_string());
        attribute_dictionary.insert("autocomplete".to_string(), "off".to_string());
        attribute_dictionary
            .insert("placeholder".to_string(), input_field.placeholder.clone());

        text_content = input_field.text.clone();
        use_pointer = true;

        match input_field.input_type {
            InputType::Default => {}
            InputType::Password => {
                attribute_dictionary.insert("type".to_string(), "password".to_string());
            }
            InputType::PhoneNumber => {
                //attribute_dictionary.insert("type".to_string(), "number".to_string());
            }
        }
    }

    if button {
        tag_name = "button".to_string();

        style_dictionary.insert(
            "-webkit-tap-highlight-color".to_string(),
            "transparent".to_string(),
        );
        style_dictionary.insert("background".to_string(), "none".to_string());
        style_dictionary.insert("cursor".to_string(), "pointer".to_string());
        use_pointer = true;
    }

    if background_color.is_some() {
        let background_color = background_color.unwrap();
        let r = (background_color.0.to_srgba().red * 256.0) as u8; //.to_string();
        let g = (background_color.0.to_srgba().green * 256.0) as u8; //.to_string();
        let b = (background_color.0.to_srgba().blue * 256.0) as u8; //.to_string();
        let a = (background_color.0.to_srgba().alpha * 256.0) as u8; //.to_string();
        let hex_color = format!("#{:02X}{:02X}{:02X}{:02X}", r, g, b, a);
        style_dictionary.insert(
            "background".to_string(),
            hex_color, // "rgba(".to_string() + r + ", " + g + ", " + b + ", " + a + ")",
        );
    }

    if control.expand_width {
        style_dictionary.insert("width".to_string(), "100%".to_string());
        style_dictionary.insert("left".to_string(), "0".to_string());
        style_dictionary.insert("right".to_string(), "0".to_string());
    } else {
        style_dictionary.insert("width".to_string(), "auto".to_string());
    }

    if control.expand_height {
        style_dictionary.insert("height".to_string(), "100%".to_string());
        style_dictionary.insert("top".to_string(), "0".to_string());
        style_dictionary.insert("bottom".to_string(), "0".to_string());
    } else {
        style_dictionary.insert("height".to_string(), "auto".to_string());
    }

    let left = control.BorderRadius.x;
    let top = control.BorderRadius.y;
    let right = control.BorderRadius.z;
    let bottom = control.BorderRadius.w;

    style_dictionary.insert(
        "border-radius".to_string(),
        format!("{top}px {right}px {bottom}px {left}px"),
    );

    if control.BorderRadius != Vec4::ZERO {
        style_dictionary.insert("overflow".to_string(), "revert".to_string());
    }

    let border_width = control.BorderWidth;
    style_dictionary.insert("border".to_string(), format!("{border_width}px solid #000"));
    style_dictionary.insert("outline".to_string(), "none".to_string());

    if image_rect.is_some() {
        let image_rect = image_rect.unwrap();
        //element_type = "img".to_string();

        //style_dictionary.insert("background".to_string(), "none".to_string());
        let brightness = &image_rect.brightness.to_string();
        style_dictionary.insert(
            "filter".to_string(),
            "brightness(".to_string() + brightness + ")",
        );

        if image_rect.multiply {
            style_dictionary.insert("mix-blend-mode".to_string(), "multiply".to_string());
        }
        if image_rect.is_nine_slice {
            tag_name = "div".to_string();

            let x = image_rect.border_image_slice.x;
            let y = image_rect.border_image_slice.y;
            let z = image_rect.border_image_slice.z;
            let w = image_rect.border_image_slice.w;
            style_dictionary.insert(
                "border-image-slice".to_string(),
                format!("{x} {y} {z} {w} fill").to_string(),
            );
            let x = image_rect.border_image_width.x;
            let y = image_rect.border_image_width.y;
            let z = image_rect.border_image_width.z;
            let w = image_rect.border_image_width.w;
            style_dictionary.insert(
                "border-image-width".to_string(),
                format!("{x}px {y}px {z}px {w}px").to_string(),
            );
            style_dictionary.insert(
                "border-image-outset".to_string(),
                "0px 0px 0px 0px".to_string(),
            );
            let image = image_rect.image.clone();
            style_dictionary
                .insert("border-image-source".to_string(), format!("url({image})"));
            style_dictionary.insert(
                "border-image-repeat".to_string(),
                "stretch stretch".to_string(),
            );
            style_dictionary.insert("border-style".to_string(), "solid".to_string());
            style_dictionary.remove("border");
        } else {
            tag_name = "div".to_string();

            //attribute_dictionary.insert("src".to_string(), image_rect.image.clone());
            let mut image = image_rect.image.clone();
            style_dictionary.remove("background");

            if image_rect.data.len() > 0 {
                // image.is_empty() {
                let b64 = general_purpose::STANDARD.encode(image_rect.data.clone());
                image = format!(
                    "data:image/jpeg;base64,@Convert.ToBase64String(electedOfficial.Picture)"
                );
            }
            if let Some(tint) = image_rect.icon_tint() {
                // A one-colour icon: the image is a mask filled with the tint.
                // The -webkit- forms are for WebKitGTK (the Tauri Linux app).
                style_dictionary.remove("filter");
                let tint = tint.to_srgba();
                style_dictionary.insert(
                    "background-color".to_string(),
                    format!("rgba({}, {}, {}, {})", (tint.red * 255.0).round(), (tint.green * 255.0).round(), (tint.blue * 255.0).round(), tint.alpha),
                );
                for prefix in ["", "-webkit-"] {
                    style_dictionary.insert(format!("{prefix}mask-image"), format!("url('{image}')"));
                    style_dictionary.insert(format!("{prefix}mask-repeat"), "no-repeat".to_string());
                    style_dictionary.insert(format!("{prefix}mask-size"), "contain".to_string());
                    style_dictionary.insert(format!("{prefix}mask-position"), "center".to_string());
                }
            } else {
                style_dictionary
                    .insert("background-image".to_string(), format!("url('{image}')"));
                style_dictionary
                    .insert("background-repeat".to_string(), "no-repeat".to_string());
                style_dictionary.insert("background-size".to_string(), "contain".to_string());
                style_dictionary
                    .insert("background-position".to_string(), "center".to_string());
            }
        }
        if let Some(aspect_ratio) = image_rect.aspect_ratio.as_ref() {
            style_dictionary.insert("min-width".to_string(), "100%".to_string());
            style_dictionary.insert("min-height".to_string(), "100%".to_string());
            style_dictionary.insert("aspect-ratio".to_string(), aspect_ratio.to_string());
        }
        if image_rect.cover_background {
            style_dictionary.insert("min-width".to_string(), "100%".to_string());
            style_dictionary.insert("min-height".to_string(), "100%".to_string());
            style_dictionary.insert("background-size".to_string(), "cover".to_string());
        }
    }

    if is_parent_container {
        style_dictionary.insert("position".to_string(), "relative".to_string());
        /*
        if control.fixed_height != -1.0 && is_h_list {
            style_dictionary.insert("margin".to_string(), "auto 0px auto 0px".to_string());
        }
        if control.fixed_width != -1.0 && is_v_list {
            style_dictionary.insert("margin".to_string(), "0px auto 0px auto".to_string());
        }
        */
    } else {
        style_dictionary.insert("position".to_string(), "absolute".to_string());

        if has_parent {
            let pivot = control.Pivot.vector_from_anchor();
            let pivot_x = &(-pivot.x * 100.0).to_string();
            let pivot_y = &(-pivot.y * 100.0).to_string();
            transform_dictionary.insert(
                "translate".to_string(),
                "(".to_string() + pivot_x + "%, " + pivot_y + "%)",
            );

            let top = &(pivot.x * 100.0).to_string();
            let left = &(pivot.y * 100.0).to_string();
            style_dictionary.insert("left".to_string(), top.to_string() + "%");
            style_dictionary.insert("top".to_string(), left.to_string() + "%");
        } else {
            // Use anchors if there isn't a parent container controlling layout
            let left_margin = &0.to_string();
            let left_pos = &control.LocalPosition.x.to_string();
            let left_pivot = &(control.fixed_width / 2.0).to_string();
            style_dictionary.insert(
                "left".to_string(),
                "calc(".to_string() + left_margin + "% + " + left_pos + "px)", //+ "px - "
                                                                               //+ left_pivot
                                                                               //+ "px)",
            );

            let top_margin = &0.to_string();
            let top_pos = &control.LocalPosition.y.to_string();
            let top_pivot = &(control.fixed_height / 2.0).to_string();
            style_dictionary.insert(
                "top".to_string(),
                "calc(".to_string() + top_margin + "% + " + top_pos + "px)", //+ "px - "
                                                                             //+ top_pivot
                                                                             //+ "px)",
            );
        }
    }

    if (!style_dictionary.contains_key("min-height")) {
        style_dictionary.insert("min-height".to_string(), "auto".to_string());
    }
    if (!style_dictionary.contains_key("min-width")) {
        style_dictionary.insert("min-width".to_string(), "auto".to_string());
    }

    style_dictionary.insert("box-sizing".to_string(), "border-box".to_string());
    style_dictionary.insert("word-break".to_string(), "break-word".to_string());

    if control.FitWidth {
        style_dictionary.insert("width".to_string(), "fit-content".to_string());
    } else if control.fixed_width > -1.0 {
        style_dictionary
            .insert("width".to_string(), control.fixed_width.to_string() + "px");
        style_dictionary.insert(
            "min-width".to_string(),
            control.fixed_width.to_string() + "px",
        );
    }

    if control.FitHeight {
        style_dictionary.insert("height".to_string(), "fit-content".to_string());
    } else if control.fixed_height > -1.0 {
        style_dictionary.insert(
            "height".to_string(),
            control.fixed_height.to_string() + "px",
        );
        style_dictionary.insert(
            "min-height".to_string(),
            control.fixed_height.to_string() + "px",
        );
    }

    let left = control.Padding.x;
    let top = control.Padding.y;
    let right = control.Padding.z;
    let bottom = control.Padding.w;

    style_dictionary.insert(
        "padding".to_string(),
        format!("{top}px {right}px {bottom}px {left}px"),
    );

    if let Some(b_label) = BLabel.as_ref() {
        tag_name = "p".to_string();
        text_content = b_label.text.to_string();
        //style_dictionary.insert("overflow".to_string(), "unset".to_string());
        style_dictionary.insert("font-family".to_string(), b_label.font.clone());

        style_dictionary.insert(
            "font-size".to_string(),
            b_label.font_size.to_string() + "px",
        );
        style_dictionary.insert("color".to_string(), get_css_string(b_label.color));

        if b_label.is_shadow {
            style_dictionary.insert(
                "text-shadow".to_string(),
                "2px 2px 15px rgba(0,0,0,.4)".to_string(),
            );
        }

        let alignment: String;
        match b_label.alignment {
            Anchor::UpperLeft | Anchor::MiddleLeft | Anchor::LowerLeft => {
                alignment = "left".to_string()
            }
            Anchor::UpperCenter | Anchor::MiddleCenter | Anchor::LowerCenter => {
                alignment = "center".to_string()
            }
            Anchor::UpperRight | Anchor::MiddleRight | Anchor::LowerRight => {
                alignment = "right".to_string()
            }
        }

        style_dictionary.insert("text-align".to_string(), alignment);

        use_pointer = true;

        // Margin override for evil fonts
        if b_label.font == "Mogra".to_string() {
            let offset = 0.0; //BLabel.FontSize / 6.0;
            style_dictionary.insert(
                "margin".to_string(),
                format!("0px 0px -{offset}px 0px").to_string(),
            );
        } else {
            style_dictionary.insert("margin".to_string(), 0.to_string());
        }

        if b_label.is_single_line {
            if !control.expand_width {
                style_dictionary
                    .insert("box-sizing".to_string(), "content-box".to_string());
                style_dictionary.insert("word-break".to_string(), "normal".to_string());
                style_dictionary.insert("width".to_string(), "max-content".to_string());
                style_dictionary.insert("flex-shrink".to_string(), "0".to_string());
            }
            style_dictionary.insert(
                "line-height".to_string(),
                b_label.font_size.to_string() + "px",
            );
        }

        if b_label.is_italic {
            style_dictionary.insert("font-style".to_string(), "italic".to_string());
        }
        if b_label.is_bold {
            style_dictionary.insert("font-weight".to_string(), "bold".to_string());
        } else {
            let font_weight = b_label.font_weight;
            style_dictionary.insert(
                "font-weight".to_string(),
                format!("{font_weight}").to_string(),
            );
        }

        if b_label.is_3d {
            let color = "#aeaeae";

            let mut depth_string = "".to_string();
            let depth = (b_label.font_size / 5.0) as i32;
            for i in 0..depth {
                let depth_val = i + 1;
                depth_string += &format!("0px {depth_val}px 0px {color}, ");
            }

            let mut stroke_string = "".to_string();
            //let depth = (BLabel.font_size / 5.0) as i32;
            let max_depth = depth + 10;
            //stroke_string += &format!("10px {max_depth}px 0 #000, -10px {max_depth}px 0 #000, -10px -10px 0 #000, 10px -10px 0 #000");

            //for i in 0..3 {
            //    let depth_val = i + 1;
            //    depth_string += &format!("1px {depth_val}px 1px {color}, ");
            //}

            style_dictionary.insert("text-shadow".to_string(), format!(r#"1px 1px 10px {color}, {depth_string} 1px 18px 6px rgba(16,16,16,0.4), 1px 22px 10px rgba(16,16,16,0.2), 1px 25px 35px rgba(16,16,16,0.2), 1px 30px 60px rgba(16,16,16,0.75)"#).to_string());

            transform_dictionary.insert("perspective".to_string(), "(1000px)".to_string());
            transform_dictionary.insert("rotateX".to_string(), "(25deg)".to_string());
        }

        if let Some(line_height) = b_label.line_height {
            style_dictionary.insert(
                "line-height".to_string(),
                format!("{line_height}px").to_string(),
            );
        }
    }

    if shadow {
        style_dictionary.insert(
            "border-color".to_string(),
            "rgba(223,225,229,0)".to_string(),
        );
        style_dictionary.insert("-webkit-appearance".to_string(), "none".to_string());
        style_dictionary.insert("-webkit-appearance".to_string(), "none".to_string());
        style_dictionary.insert(
            "-webkit-box-shadow".to_string(),
            "0 1px 10px rgb(32 33 36 / 15%) !important".to_string(),
        );
        style_dictionary.insert(
            "box-shadow".to_string(),
            "0 1px 10px rgb(32 33 36 / 15%) !important".to_string(),
        );

        // TODO: Add back in as an optional attribute
        //style_dictionary.insert(
        //    "filter".to_string(),
        //    "drop-shadow(0px 1px 6px #444)".to_string(),
        //);
    }

    if cutout {
        style_dictionary.insert("background".to_string(), "transparent".to_string());
        style_dictionary.insert("overflow".to_string(), "visible".to_string());
        style_dictionary.insert(
            "box-shadow".to_string(),
            "0 0 0 100vmax #FFFFFF".to_string(),
        );
    }

    // A base-only refresh must not overwrite a list's flex formatting.
    crate::layout::apply_display(
        &mut style_dictionary,
        control.is_visible,
        own_list,
        BLabel.is_some(),
    );

    if use_pointer {
        style_dictionary.insert("pointer-events".to_string(), "all".to_string());
    } else {
        style_dictionary.insert("pointer-events".to_string(), "none".to_string());
    }

    if control.UseBackground {
        style_dictionary.insert("background".to_string(), "white".to_string());
    }

    if control.stretch {
        style_dictionary.insert("align-self".to_string(), "stretch".to_string());
    }

    style_dictionary.insert("white-space".to_string(), "pre-wrap".to_string());

    let mut transform_style = "".to_string();

    if let Some(value) = transform_dictionary.remove("translate") {
        transform_style += &("translate".to_string() + &value + " ");
    }

    if let Some(value) = transform_dictionary.remove("scale") {
        transform_style += &("scale".to_string() + &value + " ");
    }

    for (key, value) in transform_dictionary {
        transform_style += &(key + &value + " ");
    }

    style_dictionary.insert("transform".to_string(), transform_style.to_string());

    ElementSpec { tag: tag_name, attributes: attribute_dictionary, style: style_dictionary, text: (BLabel.is_some() || input_field.is_some()).then_some(text_content) }
}

/// The flex layout of a vertical or horizontal list. Base rendering owns `display`.
pub fn list_style(vlist: Option<&VList>, hlist: Option<&HList>, grid: bool) -> HashMap<String, String> {
    let mut style_dictionary = HashMap::<String, String>::new();
    if vlist.is_some() {
        let vlist = vlist.unwrap();
        style_dictionary.insert("flex-direction".to_string(), "column".to_string());
        match vlist.anchor {
            Anchor::UpperLeft => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe start".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "start".to_string());
            }
            Anchor::UpperCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe start".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::MiddleLeft => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe center".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "start".to_string());
            }
            Anchor::MiddleCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe center".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::LowerCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe end".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::LowerRight => {
                style_dictionary
                    .insert("justify-content".to_string(), "safe end".to_string());
                style_dictionary.insert("align-content".to_string(), "end".to_string());
                style_dictionary.insert("align-items".to_string(), "end".to_string());
            }
            _other => {
                style_dictionary
                    .insert("justify-content".to_string(), "center".to_string());
            }
        }

        style_dictionary.insert("gap".to_string(), vlist.spacing.to_string() + "px");
        if vlist.wrapped {
            style_dictionary.insert("flex-wrap".to_string(), "wrap".to_string());
        }

        if vlist.stretch_children {
            style_dictionary.insert("align-items".to_string(), "stretch".to_string());
        }
    }

    if hlist.is_some() {
        let hlist = hlist.unwrap();
        style_dictionary.insert("flex-direction".to_string(), "row".to_string());
        match hlist.anchor {
            Anchor::UpperLeft => {
                style_dictionary.insert("justify-content".to_string(), "start".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "start".to_string());
            }
            Anchor::UpperCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "center".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "start".to_string());
            }
            Anchor::UpperRight => {
                style_dictionary.insert("justify-content".to_string(), "end".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "start".to_string());
            }
            Anchor::MiddleLeft => {
                style_dictionary.insert("justify-content".to_string(), "start".to_string());
                style_dictionary.insert("align-content".to_string(), "start".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::MiddleCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "center".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::MiddleRight => {
                style_dictionary.insert("justify-content".to_string(), "end".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
            Anchor::LowerLeft => {
                style_dictionary.insert("justify-content".to_string(), "start".to_string());
                style_dictionary.insert("align-content".to_string(), "end".to_string());
                style_dictionary.insert("align-items".to_string(), "end".to_string());
            }
            Anchor::LowerCenter => {
                style_dictionary
                    .insert("justify-content".to_string(), "center".to_string());
                style_dictionary.insert("align-content".to_string(), "end".to_string());
                style_dictionary.insert("align-items".to_string(), "end".to_string());
            }
            _other => {
                style_dictionary
                    .insert("justify-content".to_string(), "center".to_string());
                style_dictionary.insert("align-content".to_string(), "center".to_string());
                style_dictionary.insert("align-items".to_string(), "center".to_string());
            }
        }

        style_dictionary.insert("gap".to_string(), hlist.spacing.to_string() + "px");
        if hlist.wrapped {
            style_dictionary.insert("flex-wrap".to_string(), "wrap".to_string());
        }

        if hlist.stretch_children {
            style_dictionary.insert("align-items".to_string(), "stretch".to_string());
        }
    }

    // Todo: Flesh out or get rid of--vertical and horizontal lists can already function as grids when wrapping is enabled
    if grid {
        //display: grid
        //grid-gap: 0px
        //grid-template-columns: repeat(auto-fit, 50%)
        style_dictionary.insert("background".to_string(), "none".to_string());
    }
    style_dictionary
}
