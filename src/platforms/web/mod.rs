mod routing;
//use bevy::ecs::world::Command;
pub use routing::*;

mod main_js;

use flux::prelude::*;
use flux::prelude::Button;

//use std::collections::HashMap;

//use bevy::hierarchy::HierarchyEvent;
use bevy::prelude::*;

use bevy::ecs::{event::Event, message::MessageWriter};

use wasm_bindgen::{JsCast, prelude::*};

use web_sys::{Document, Element, HtmlElement, HtmlIFrameElement, HtmlInputElement, HtmlTextAreaElement, Window};

use lazy_static::lazy_static;

use base64::{Engine as _, engine::general_purpose};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use web_sys::HtmlDivElement;

use common::prelude::*;
use web_sys::js_sys::{self, Array, Reflect};

use regex::Regex;
use wasm_bindgen::prelude::*;
use web_sys::window;

use crate::RouteChange;

//use bevy_cobweb::prelude::*;

lazy_static! {
    pub static ref ROUTE_CHANNEL: Mutex<(Sender<RouteChange>, Receiver<RouteChange>)> = {
        let (tx, rx) = std::sync::mpsc::channel();
        Mutex::new((tx, rx))
    };
}

// To search in web app: //*[@bevy-native-id='4294967567']
const BEVY_NATIVE_ID_ATTRIBUTE: &str = "bevy-native-id";

pub fn is_mobile() -> bool {
    let navigator = window().unwrap().navigator();
    let user_agent = navigator.user_agent().unwrap_or_else(|_| String::new());
    //let vendor = navigator.vendor().unwrap_or_else(|_| String::new());

    let regex_pattern = r"(android|bb\d+|meego).+mobile|avantgo|bada\/|blackberry|blazer|compal|elaine|fennec|hiptop|iemobile|ip(hone|od)|iris|kindle|lge |maemo|midp|mmp|mobile.+firefox|netfront|opera m(ob|in)i|palm( os)?|phone|p(ixi|re)\/|plucker|pocket|psp|series(4|6)0|symbian|treo|up\.(browser|link)|vodafone|wap|windows ce|xda|xiino|1207|6310|6590|3gso|4thp|50[1-6]i|770s|802s|a wa|abac|ac(er|oo|s\-)|ai(ko|rn)|al(av|ca|co)|amoi|an(ex|ny|yw)|aptu|ar(ch|go)|as(te|us)|attw|au(di|\-m|r |s )|avan|be(ck|ll|nq)|bi(lb|rd)|bl(ac|az)|br(e|v)w|bumb|bw\-(n|u)|c55\/|capi|ccwa|cdm\-|cell|chtm|cldc|cmd\-|co(mp|nd)|craw|da(it|ll|ng)|dbte|dc\-s|devi|dica|dmob|do(c|p)o|ds(12|\-d)|el(49|ai)|em(l2|ul)|er(ic|k0)|esl8|ez([4-7]0|os|wa|ze)|fetc|fly(\-|_)|g1 u|g560|gene|gf\-5|g\-mo|go(\.w|od)|gr(ad|un)|haie|hcit|hd\-(m|p|t)|hei\-|hi(pt|ta)|hp( i|ip)|hs\-c|ht(c(\-| |_|a|g|p|s|t)|tp)|hu(aw|tc)|i\-(20|go|ma)|i230|iac( |\-|\/)|ibro|idea|ig01|ikom|im1k|inno|ipaq|iris|ja(t|v)a|jbro|jemu|jigs|kddi|keji|kgt( |\/)|klon|kpt |kwc\-|kyo(c|k)|le(no|xi)|lg( g|\/(k|l|u)|50|54|\-[a-w])|libw|lynx|m1\-w|m3ga|m50\/|ma(te|ui|xo)|mc(01|21|ca)|m\-cr|me(rc|ri)|mi(o8|oa|ts)|mmef|mo(01|02|bi|de|do|t(\-| |o|v)|zz)|mt(50|p1|v )|mwbp|mywa|n10[0-2]|n20[2-3]|n30(0|2)|n50(0|2|5)|n7(0(0|1)|10)|ne((c|m)\-|on|tf|wf|wg|wt)|nok(6|i)|nzph|o2im|op(ti|wv)|oran|owg1|p800|pan(a|d|t)|pdxg|pg(13|\-([1-8]|c))|phil|pire|pl(ay|uc)|pn\-2|po(ck|rt|se)|prox|psio|pt\-g|qa\-a|qc(07|12|21|32|60|\-[2-7]|i\-)|qtek|r380|r600|raks|rim9|ro(ve|zo)|s55\/|sa(ge|ma|mm|ms|ny|va)|sc(01|h\-|oo|p\-)|sdk\/|se(c(\-|0|1)|47|mc|nd|ri)|sgh\-|shar|sie(\-|m)|sk\-0|sl(45|id)|sm(al|ar|b3|it|t5)|so(ft|ny)|sp(01|h\-|v\-|v )|sy(01|mb)|t2(18|50)|t6(00|10|18)|ta(gt|lk)|tcl\-|tdg\-|tel(i|m)|tim\-|t\-mo|to(pl|sh)|ts(70|m\-|m3|m5)|tx\-9|up(\.b|g1|si)|utst|v400|v750|veri|vi(rg|te)|vk(40|5[0-3]|\-v)|vm40|voda|vulc|vx(52|53|60|61|70|80|81|83|85|98)|w3c(\-| )|webc|whit|wi(g |nc|nw)|wmlb|wonu|x700|yas\-|your|zeto|zte\-";

    let re = Regex::new(regex_pattern).unwrap();
    re.is_match(&user_agent) // || re.is_match(&vendor)
}

pub fn setup() {
    let window = web_sys::window().expect("no global `window` exists");
    let location = window.location();

    let closure = Closure::wrap(Box::new(move || {
        send_route_change();
    }) as Box<dyn FnMut()>);

    window
        .add_event_listener_with_callback("popstate", closure.as_ref().unchecked_ref())
        .unwrap();
    closure.forget();

    send_route_change();
}

pub fn create_iframe_element() -> Result<(), JsValue> {
    let window: Window = web_sys::window().expect("no global `window` exists");
    let document: Document = window.document().expect("should have a document on window");
    let body = document.body().expect("document should have a body");

    let element = document.create_element("iframe")?;
    let iframe = element.clone().dyn_into::<HtmlIFrameElement>()?;

    iframe.set_width("560");
    iframe.set_height("315");
    iframe.set_src("https://www.youtube.com/embed/xfDzXkRhFsE");
    iframe.set_title("YouTube video player");
    iframe.set_frame_border("0");
    //iframe.set_allow("accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share;");
    iframe.set_allow_fullscreen(true);

    //let style = iframe.style();
    element.set_attribute(
        "style",
        "border-radius: 10px; box-shadow: 0 1px 6px rgb(32 33 36 / 28%)",
    );

    body.append_child(&iframe)?;

    Ok(())
}

pub fn iframe_change_detection(
    _commands: Commands,
    _query: Query<(Entity, &Control, Ref<IFrame>)>,
) {
}

pub fn BLabel_change_detection(
    _commands: Commands,
    _query: Query<(Entity, &Control, Ref<TextLabel>)>,
) {
}

pub fn list_change_detection(
    _commands: Commands,
    query: Query<(
        Entity,
        Ref<Control>,
        &Container,
        Option<Ref<ChildOf>>,
        Option<Ref<VList>>,
        Option<Ref<HList>>,
        Option<Ref<GridList>>,
    )>,
) {
    for (entity, control, _contianer, parent, vlist, hlist, grid_list) in &query {
        let mut style_dictionary = HashMap::<String, String>::new();

        if control.is_changed()
            || parent.is_some_and(|x| x.is_changed())
            || vlist.as_ref().is_some_and(|x| x.is_changed())
            || hlist.as_ref().is_some_and(|x| x.is_changed())
            || grid_list.as_ref().is_some_and(|x| x.is_changed())
        {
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
            if grid_list.is_some() {
                let _grid_list = grid_list.unwrap();
                //display: grid
                //grid-gap: 0px
                //grid-template-columns: repeat(auto-fit, 50%)
                style_dictionary.insert("background".to_string(), "none".to_string());
            }

            // Display/visibility belongs to base_change_detection.

            let element = add_or_get_element(entity, None);
            insert_style(&element, style_dictionary);
        }
    }
}

pub fn base_change_detection(
    _commands: Commands,
    query: Query<(
        Entity,
        Ref<Control>,
        Option<Ref<Transform>>,
        Option<Ref<ChildOf>>,
        Option<Ref<HScroll>>,
        Option<Ref<VScroll>>,
        Option<Ref<BackgroundColor>>,
        Option<Ref<ImageRect>>,
        Option<Ref<TextLabel>>,
        Option<Ref<InputField>>,
        Option<Ref<Shadow>>,
        Option<Ref<Button>>,
        Option<Ref<Name>>,
        Option<Ref<VList>>,
        Option<Ref<HList>>,
    )>,
    parent_container_query: Query<(&Container, Option<&VList>, Option<&HList>)>,
    cutout_overlay_query: Query<Entity, With<CutoutOverlay>>,
    trusted_markup_query: Query<(), With<TrustedMarkup>>,
) {
    for (
        entity,
        control,
        transform,
        parent,
        hscroll,
        vscroll,
        background_color,
        image_rect,
        BLabel,
        input_field,
        shadow,
        button,
        name,
        own_vlist,
        own_hlist,
    ) in &query
    {
        /*
        if control.is_changed() {
            let id = entity.to_bits().to_string();
            info!("Control with ID {id} was changed! Re-rendering.");
        }
        */

        if control.is_changed()
            || transform.as_ref().is_some_and(|x| x.is_changed())
            || parent.as_ref().is_some_and(|x| x.is_changed())
            || image_rect.as_ref().is_some_and(|x| x.is_changed())
            || BLabel.as_ref().is_some_and(|x| x.is_changed())
            || input_field.as_ref().is_some_and(|x| x.is_changed())
            || background_color.as_ref().is_some_and(|x| x.is_changed())
            || name.as_ref().is_some_and(|x| x.is_changed())
            || own_vlist.as_ref().is_some_and(|x| x.is_changed())
            || own_hlist.as_ref().is_some_and(|x| x.is_changed())
        {
            // Used for debugging
            /*
            let id = entity.to_bits().to_string();
            let was_control_changed = changed_control.is_some_and(|x| x);
            let was_parent_changed = changed_parent.is_some_and(|x| x);
            let was_BLabel_changed = changed_BLabel.is_some_and(|x| x);
            let was_input_changed = changed_input_field.is_some_and(|x| x);

            console::log!(format!("CHANGED ENTITY: {id}.\nCONTROL CHANGED: {was_control_changed}.\nPARENT CHANGED: {was_parent_changed}.\nBLabel CHANGED: {was_BLabel_changed}.\nINPUT CHANGED: {was_input_changed}"));
            */

            let mut is_number = false;
            let mut tag_name = "div".to_string();
            let mut attribute_dictionary = HashMap::<String, String>::new();
            let mut style_dictionary = HashMap::<String, String>::new();
            let mut transform_dictionary = HashMap::<String, String>::new();

            let mut text_content = "".to_string();
            let mut use_pointer = false;

            let mut is_parent_container = false;
            let mut is_v_list = false;
            let mut is_h_list = false;

            if !control.ignore_layout {
                if parent.is_some() {
                    let parent = parent.as_ref().unwrap();

                    let parent_container = parent_container_query.get(parent.parent());
                    if parent_container.is_ok() {
                        let (_container, _vlist, _hlist) = parent_container.unwrap();
                        is_v_list = _vlist.is_some();
                        is_h_list = _hlist.is_some();
                        is_parent_container = true;
                    }
                }
            }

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

            if vscroll.is_some() {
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
                        is_number = true;
                        //attribute_dictionary.insert("type".to_string(), "number".to_string());
                    }
                }
            }

            if button.is_some() {
                let _image_button = button.unwrap();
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
                    style_dictionary
                        .insert("background-image".to_string(), format!("url('{image}')"));
                    style_dictionary
                        .insert("background-repeat".to_string(), "no-repeat".to_string());
                    style_dictionary.insert("background-size".to_string(), "contain".to_string());
                    style_dictionary
                        .insert("background-position".to_string(), "center".to_string());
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

                if parent.is_some() {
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

            if shadow.is_some() {
                let _shadow = shadow.unwrap();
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

            if cutout_overlay_query.get(entity).is_ok() {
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
                own_vlist.is_some() || own_hlist.is_some(),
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

            let element = add_or_get_element(entity, Some(tag_name));

            if is_number {
                // TODO: Rework
                //unsafe { main_js::phoneNumber(element.clone()); };
            }

            for (key, val) in attribute_dictionary {
                element.set_attribute(&key, &val);
            }

            insert_style(&element, style_dictionary);

            if BLabel.is_some() {
                // Labels show text from records and people: plain text unless the
                // app marked this label's own markup as trusted.
                if trusted_markup_query.contains(entity) {
                    element.set_inner_html(&text_content);
                } else {
                    element.set_text_content(Some(&text_content));
                }
            }

            if let Some(field) = input_field.as_ref() {
                set_field_read_only(&element, field.read_only);
                // Preserve pending browser input until event_detection consumes it.
                if element.get_attribute("was_input").is_none() && field_value(&element).is_some_and(|value| value != field.text) {
                    set_field_value(&element, &field.text);
                }
            }

            //if let Ok(input_element) = element.clone().dyn_into::<HtmlInputElement>() {
            //input_element.set_value(&text_content);
            //}

            // Add hook to button click event
            if input_field.is_some() {
                let _input_field = input_field.unwrap();
                // In a text area Enter starts a new line; it doesn't submit.
                let multiline = _input_field.multiline;

                let e = element.clone();
                let f = Closure::wrap(Box::new(move |ev: web_sys::KeyboardEvent| {
                    if ev.key() == "Enter" && !multiline {
                        //console::info!("Enter key pressed!");
                        let _ = e.set_attribute("was_submitted", &true.to_string());
                    }
                }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);

                let _ = element
                    .add_event_listener_with_callback("keypress", f.as_ref().unchecked_ref());
                f.forget();

                let e = element.clone();
                let f = Closure::wrap(Box::new(move |_ev: web_sys::Event| {
                    let _ = e.set_attribute("was_input", &true.to_string());
                }) as Box<dyn FnMut(web_sys::Event)>);

                let _ =
                    element.add_event_listener_with_callback("input", f.as_ref().unchecked_ref());
                f.forget();
            }
        }
    }
}

/// The value of an `<input>` or `<textarea>`.
fn field_value(element: &Element) -> Option<String> {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() { return Some(input.value()); }
    element.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value)
}

fn set_field_value(element: &Element, value: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() { input.set_value(value); }
    else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() { area.set_value(value); }
}

fn set_field_read_only(element: &Element, read_only: bool) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() { input.set_read_only(read_only); }
    else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() { area.set_read_only(read_only); }
}

//pub fn get_page_origin() -> String {
//    return web::get_page_origin().unwrap()
//}

pub fn update_heirarchy(
    //mut ev_hierarchy: MessageReader<HierarchyEvent>,
    trigger: On<Add<ChildOf>>,
    query: Query<(&ChildOf)>,
    parents_query: Query<(Entity, &Children), Changed<Children>>,
) {
    let child = trigger.entity;
    let parent = query.get(trigger.entity).unwrap().parent();

    let child_element = add_or_get_element(child, None);

    let _child_id = child.to_bits().to_string();
    let _parent_id = parent.to_bits().to_string();
    //console::info!(format!("Parent of {_child_id} changed to {_parent_id}!"));

    //if let Some(child) = result {
    //let child = result.unwrap();
    let parent_element = add_or_get_element(parent, None);
    let _ = parent_element.append_child(&child_element);
    /*
    for (parent_entity, children) in &parents_query {
        for child in children.iter() {
            let result = get_element(*child);

            let _child_id = child.to_bits().to_string();
            let _parent_id = parent_entity.to_bits().to_string();
            console::info!(format!("Parent of {_child_id} changed to {_parent_id}!"));

            //if let Some(child) = result {
            let child = result.unwrap();
            let parent_element = get_element(parent_entity).unwrap();
            parent_element.append_child(&child);
            //}
        }
    }
     */
}

pub fn is_extension() -> bool {
    get_url().starts_with("chrome-extension://")
}

pub fn is_localhost() -> bool {
    let url = get_url();
    url.starts_with("http://localhost") || url.starts_with("https://localhost")
}

fn get_url() -> String {
    let url = web_sys::window()
        .unwrap()
        .document()
        .unwrap()
        .url()
        .expect("Could not get window URL!");

    url
}

pub async fn import_font(font_name: String, font_path: String) {
    let _link = get_document().create_element("link").unwrap();
    let fontface =
        web_sys::FontFace::new_with_str(&font_name, &format!("url({})", font_path)).unwrap();
    let promise = fontface.load().unwrap();
    let _result = wasm_bindgen_futures::JsFuture::from(promise).await;

    get_document().fonts().add(&fontface).unwrap();
}

pub fn write_event(key: &str, value: String) {
    let _ = get_root_element().unwrap().set_attribute(key, &value);
}

pub fn read_event(key: &str) -> Option<String> {
    get_root_element().unwrap().get_attribute(key)
}

pub fn clear_event(key: &str) {
    let _ = get_root_element().unwrap().remove_attribute(key);
}

pub fn get_root_element() -> Option<Element> {
    get_document().get_element_by_id("bevy-native-root")
}

pub fn get_node(entity: Entity) -> Option<web_sys::Node> {
    let element = get_element(entity);
    element.as_ref()?;
    Some(element.unwrap().dyn_into::<web_sys::Node>().unwrap())
}

pub fn insert_style(element: &Element, mut target_style_dictionary: HashMap<String, String>) {
    let source_style_dictionary = element.get_attribute("style");
    if let Some(source_style_dictionary) = source_style_dictionary {
        let key_value_pairs = source_style_dictionary.split("; ");
        for key_value_pair in key_value_pairs {
            if !key_value_pair.trim_start().trim_end().is_empty() {
                let key_and_value: Vec<&str> = key_value_pair.split(':').collect();
                if key_and_value.len() > 1 {
                    let key = key_and_value[0].trim_start().trim_end();
                    let value = key_and_value[1].trim_start().trim_end();

                    if !target_style_dictionary.contains_key(key) {
                        target_style_dictionary.insert(key.to_string(), value.to_string());
                    }
                } else {
                    println!("WARNING. Invalid CSS style: {}", key_value_pair);
                }
            }
        }
    }

    let mut styleString: String = "".to_string();
    for (key, val) in target_style_dictionary {
        let res = key.clone() + ": " + &val + "; ";
        styleString += &res;
    }

    element.set_attribute("style", &styleString);
}

pub fn create_element(tag_name: Option<String>) -> Element {
    let document = get_document();
    let _body = document.body().expect("document should have a body");

    let _element_type: String;
    if tag_name.is_none() {
        _element_type = "div".to_string();
    } else {
        _element_type = tag_name.unwrap();
    }

    let element = document.create_element(&_element_type).unwrap();

    let root_element = get_root_element().expect("Failed to get child of body!");
    root_element.append_child(&element).unwrap();
    element
}

pub fn add_or_get_element(entity: Entity, tag_name: Option<String>) -> Element {
    let document = get_document();

    let _body = document.body().expect("document should have a body");

    let mut element = if let Some(element) = get_element(entity) {
        if let Some(tag_name) = &tag_name {
            if element.tag_name().to_lowercase() != tag_name.to_string() {
                debug!(
                    "Changing element tag from {} to {}",
                    element.tag_name(),
                    tag_name
                );

                Some(change_element_tag(entity, tag_name).expect("Failed to transform tag"))
            } else {
                Some(element)
            }
        } else {
            Some(element)
        }
    } else {
        None
    };

    if element.is_none() {
        //if (!control_tracker.is_added()) {
        //    console::info!(format!("CHANGED PROBLEM!"));
        //}
        create_element_with_callbacks(entity, tag_name)
    } else {
        element.unwrap()
    }
}

fn create_element_with_callbacks(entity: Entity, tag_name: Option<String>) -> Element {
    let element = create_element(tag_name);

    let silk_id = entity.to_bits().to_string();
    let _ = element.set_attribute(BEVY_NATIVE_ID_ATTRIBUTE, &silk_id.clone());

    let e = element.clone();
    let f = Closure::wrap(Box::new(move |ev: js_sys::Array| {
        let entry = web_sys::ResizeObserverEntry::from(ev.get(0));
        let width = entry.content_rect().width();
        let height = entry.content_rect().height();
        //console::log!(width);
        let _ = e.set_attribute("width_change", &width.to_string());
        let _ = e.set_attribute("height_change", &height.to_string());
    }) as Box<dyn FnMut(js_sys::Array)>);
    let observer = web_sys::ResizeObserver::new(f.as_ref().unchecked_ref()).unwrap();
    f.forget();
    let e = element.clone();
    observer.observe(&e);

    let e = element.clone();
    let f = Closure::wrap(Box::new(move || {
        let _ = e.set_attribute("was_clicked", &true.to_string());
    }) as Box<dyn FnMut()>);
    let _ = element.add_event_listener_with_callback("click", f.as_ref().unchecked_ref());
    f.forget();

    let e = element.clone();
    let f = Closure::wrap(Box::new(move || {
        let _ = e.set_attribute("was_focused", &true.to_string());
    }) as Box<dyn FnMut()>);
    let _ = element.add_event_listener_with_callback("onfocusin", f.as_ref().unchecked_ref());
    f.forget();

    let e = element.clone();
    let f = Closure::wrap(Box::new(move || {
        let _ = e.set_attribute("was_unfocused", &true.to_string());
    }) as Box<dyn FnMut()>);
    let _ = element.add_event_listener_with_callback("onfocusout", f.as_ref().unchecked_ref());
    f.forget();

    let e = element.clone();
    let s_id = silk_id.clone();
    let f = Closure::wrap(Box::new(move || {
        let e = e.clone();
        let _ = e.set_attribute("was_mouse_over", &false.to_string());
        if let Ok(e) = e.dyn_into::<HtmlDivElement>() {
            let width = e.offset_width();
            let height = e.offset_height();
            //console::log!(format!("{s_id} MOUSE LEAVE: {width}, {height}"))
        }
    }) as Box<dyn FnMut()>);
    let _ = element.add_event_listener_with_callback("mouseleave", f.as_ref().unchecked_ref());
    f.forget();

    let e = element.clone();
    let s_id = silk_id.clone();
    let f = Closure::wrap(Box::new(move || {
        let e = e.clone();
        let _ = e.set_attribute("was_mouse_over", &true.to_string());
        if let Ok(e) = e.dyn_into::<HtmlDivElement>() {
            let width = e.offset_width();
            let height = e.offset_height();
            //console::log!(format!("{s_id} MOUSE ENTER: {width}, {height}"))
        }
    }) as Box<dyn FnMut()>);
    let _ = element.add_event_listener_with_callback("mouseenter", f.as_ref().unchecked_ref());
    f.forget();

    element
}

/// Transforms an element (by id or element ref) into a different tag type, preserving
/// attributes, children, and inline styles. Mirrors the given JS function.
pub fn change_element_tag(entity: Entity, tag_name: &str) -> Result<Element, JsValue> {
    // Resolve `elem` from either an HtmlElement or an id string
    let element: HtmlElement = get_element(entity)
        .expect("Failed to find element to change tag")
        .clone()
        .dyn_into::<HtmlElement>()?;

    // Guard: must still be an HtmlElement, with a parent
    let parent = element
        .parent_node()
        .ok_or_else(|| js_sys::Error::new("element has no parent"))?;

    let new_element: Element = create_element_with_callbacks(entity, Some(tag_name.to_string()));

    // Copy attributes
    let attrs = element.get_attribute_names();

    for entry in element.get_attribute_names() {
        let key = entry.as_string().unwrap();
        let value = element.get_attribute(&key).unwrap();
        new_element.set_attribute(&key, &value)?;
    }

    // Move all children (like the JS, always take first child until none left)
    // Using Node methods because `append_child` works on Node.
    let new_node_node: &web_sys::Node = new_element.as_ref();
    let elem_node: &web_sys::Node = element.as_ref();
    while let Some(child) = elem_node.first_child() {
        new_node_node.append_child(&child)?;
    }

    // Copy inline style (cssText)
    let css_text = element.style().css_text();
    new_element
        .dyn_ref::<HtmlElement>()
        .ok_or_else(|| js_sys::Error::new("new_node is not an HtmlElement"))?
        .style()
        .set_css_text(&css_text);

    // Replace in DOM
    parent.replace_child(new_element.as_ref(), element.as_ref())?;
    Ok(new_element)
}

/// Mirror each `StyleClass` onto its element's `class` attribute. Elements
/// are created a frame or more after their entity, so changed classes wait in
/// `pending` until their element exists.
pub fn apply_style_classes(changed: Query<Entity, Changed<StyleClass>>, classes: Query<&StyleClass>, mut pending: Local<Vec<Entity>>) {
    pending.extend(changed.iter());
    if pending.is_empty() { return; }
    pending.sort();
    pending.dedup();
    pending.retain(|entity| {
        let Ok(class) = classes.get(*entity) else { return false };
        let Some(element) = get_element(*entity) else { return true };
        if element.get_attribute("class").as_deref() != Some(class.names.as_str()) { let _ = element.set_attribute("class", &class.names); }
        false
    });
}

pub fn get_element(entity: Entity) -> Option<Element> {
    let id = entity.to_bits().to_string();
    get_element_from_str(id)
}

pub fn get_element_from_str(id: String) -> Option<Element> {
    get_document()
        .query_selector(&format!(r#"[{BEVY_NATIVE_ID_ATTRIBUTE}="{id}"]"#))
        .unwrap()
}

pub fn get_document() -> web_sys::Document {
    let window = web_sys::window().expect("no global `window` exists");
    window.document().expect("should have a document on window")
}

pub fn get_css_string(color: Color) -> String {
    let r = color.to_srgba().red * 255.0;
    let g = color.to_srgba().green * 255.0;
    let b = color.to_srgba().blue * 255.0;
    format!("rgb({r}, {g}, {b})")
}

pub fn remove_detection(mut removals: RemovedComponents<Control>) {
    for entity in removals.read() {
        //console::info!("DELETED {}", entity.to_bits().to_string());
        if let Some(element) = get_element(entity) {
            element.remove();
        }
    }
}

pub fn on_show_detection(
    mut commands: Commands,
    mut query: Query<(Entity, &mut Control, &mut OnShow), Changed<Control>>,
) {
    for (entity, mut control, mut on_show) in query.iter_mut() {
        if control.is_visible && !on_show.was_visible || !control.is_visible && on_show.was_visible
        {
            on_show.was_visible = control.is_visible;
            if control.is_visible {
                //log(format!("SHOWN: {}", entity.to_bits().to_string()));
                //let c: &mut Commands<'_, '_> = &mut commands;
                commands.entity(entity).insert(Shown {});
                if let Some(system) = on_show.func.as_ref() {
                    system.call(&mut commands, entity);
                }
            }
        }
    }
}

pub fn event_detection(
    //world: &mut World,
    mut commands: Commands,
    mut ev_click: MessageWriter<ClickEvent>,
    mut ev_submit: MessageWriter<SubmitEvent>,
    mut ev_snap_scroll_y: MessageReader<SnapScrollY>,
    mut query: Query<(
        Entity,
        &mut Control,
        //Option<Changed<Control>>,
        //Option<&mut OnShow>,
        Option<&mut InteractState>,
        Option<&mut OnClick>,
        Option<&mut BButton>,
        Option<&mut InputField>,
    )>,
) {
    // Manufacture the element we're gonna append
    let document = get_document();
    let _body = document.body().expect("document should have a body");

    for ev in ev_snap_scroll_y.read() {
        let element: Element = add_or_get_element(ev.0, None);
        element.set_scroll_top(element.scroll_height() as f64);
        //console::log!("SNAPPING SCROLL Y");
    }

    for (entity, mut control, mut interact_state, on_click, button, input_field) in query.iter_mut()
    {
        let element = get_element(entity);
        if element.is_some() {
            let element = element.unwrap();

            //control.ScrollTop = element.scroll_top() as f32;

            if let Some(mut interact_state) = interact_state {
                let was_hover = element.get_attribute("was_mouse_over");
                if let Some(was_hover) = was_hover {
                    let was_hover: bool = was_hover.parse().unwrap();
                    let _ = element.remove_attribute("was_mouse_over");
                    //console::log!("MOUSE OVER");
                    interact_state.is_hovering = was_hover;
                    commands.entity(entity).insert(BindableChanged {});
                }

                let was_focused = element.get_attribute("was_focused");
                if was_focused.is_some() {
                    //console::info!(format!("{} focused.", entity.to_bits().to_string()));

                    let _ = element.remove_attribute("was_focused");
                    interact_state.is_focused = false;
                    commands.entity(entity).insert(BindableChanged {});
                }

                let _was_unfocused = element.get_attribute("was_unfocused");
                if was_focused.is_some() {
                    //console::info!(format!("{} unfocused.", entity.to_bits().to_string()));

                    let _ = element.remove_attribute("was_unfocused");
                    interact_state.is_focused = false;
                    commands.entity(entity).insert(BindableChanged {});
                }
                /*
                let was_clicked = element.get_attribute("was_clicked");
                if was_clicked.is_some() {
                    console::info!(format!("{} clicked.", entity.to_bits().to_string()));

                    element.remove_attribute("was_clicked");
                    interact_state.is_focused = false;
                    commands.entity(entity).insert(BindableChanged {});
                }
                */
            }

            if let Some(width) = element.get_attribute("width_change") {
                let width = width.parse().unwrap();
                let height = element
                    .get_attribute("height_change")
                    .unwrap()
                    .parse()
                    .unwrap();
                // Measurements are feedback, not layout requests. Equal observations
                // must not repeatedly mark Control changed and schedule new renders.
                if control.width != width {
                    control.width = width;
                }
                if control.height != height {
                    control.height = height;
                }
                let _ = element.remove_attribute("width_change");
                let _ = element.remove_attribute("height_change");
            }
            // May return as None if Control was just added
            // TODO: Possibly handle additions using Changed here rather than a separate system
            if let Some(mut input_field) = input_field {
                let was_input = element.get_attribute("was_input");
                if was_input.is_some() {
                    let _ = element.remove_attribute("was_input");

                    if !input_field.read_only {
                        if let Some(value) = field_value(&element) { input_field.text = value; }
                    } else {
                        set_field_value(&element, &input_field.text);
                    }
                }

                let was_submitted = element.get_attribute("was_submitted");
                if was_submitted.is_some() {
                    let _ = element.remove_attribute("was_submitted");
                    //console::info!(format!("{} submitted.", entity.to_bits().to_string()));
                    if input_field.read_only {
                        continue;
                    }
                    ev_submit.write(SubmitEvent(entity));
                    if let Some(on_submitted) = input_field.on_submitted.as_ref() {
                        commands.run_system(*on_submitted);
                    }
                }
            }

            if let Some(on_click) = on_click.as_ref() {
                let was_clicked = element.get_attribute("was_clicked");
                if was_clicked.is_some() {
                    let _ = element.remove_attribute("was_clicked");

                    on_click.func.call(&mut commands, entity);

                    //.call(&mut commands);
                    ev_click.write(ClickEvent(entity));
                }
            } else if let Some(button) = button.as_ref() {
                let was_clicked = element.get_attribute("was_clicked");
                if was_clicked.is_some() {
                    //console::info!(format!("{} clicked.", entity.to_bits().to_string()));

                    let _ = element.remove_attribute("was_clicked");
                    if let Some(on_click) = button.on_click.as_ref() {
                        commands.run_system(*on_click);
                    }
                    ev_click.write(ClickEvent(entity));
                }
            }
            /*
            console::info!("{}'s parent changed: {}.", entity.to_bits().to_string(), parent.to_bits().to_string());
            let document = get_document();
            let element = document.get_element_by_id(&entity.to_bits().to_string()).expect("Failed to get element from entity ID!");
            let parent_element = document.get_element_by_id(&parent.to_bits().to_string()).expect("Failed to get parent from entity ID!");
            parent_element.append_child(&element);
            */
        }
    }
}
