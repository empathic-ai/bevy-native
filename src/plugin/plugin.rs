use crate::*;
use bevy::{ecs::schedule::ScheduleConfigs, prelude::*};
#[cfg(feature = "native_ui")]
use bevy_hotpatching_experiments::SimpleSubsecondSystemSet;
use flux::prelude::*;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use bevy_trait_query::RegisterExt;

pub struct BevyNative;

#[derive(SystemSet, Debug, Hash, PartialEq, Eq, Clone)]
pub enum UISets {
    RenderUI,
}

impl Plugin for BevyNative {
    fn build(&self, app: &mut App) {
        #[cfg(feature = "native_ui")]
        #[cfg(target_arch = "wasm32")]
        app.register_component_as::<dyn BindableList, AutoBindableList>()
            //.register_component_as::<dyn Bindable, AutoBindable>()
            //.register_component_as::<dyn Bindable, UsageView>()
            //.register_component_as::<dyn Bindable, InteractState>()
            //.register_component_as::<dyn Bindable, SearchInput>()
            //.add_plugins((bevy::MinimalPlugins, bevy::hierarchy::HierarchyPlugin))
            //.insert_resource(client)
            .add_message::<RouteChange>()
            .add_message::<LogoutEvent>()
            .add_message::<HostGameEvent>()
            .add_message::<UpdateChatEvent>()
            //.add_message::<CancelSubscriptionEvent>()
            //.add_message::<aws_client::NetworkEvent>()
            .add_message::<SignUpEvent>()
            .add_message::<LogInEvent>()
            .add_message::<ClickEvent>()
            .add_message::<SubmitEvent>()
            .add_message::<SnapScrollY>()
            .init_resource::<RouteState>()
            .configure_sets(
                PreUpdate,
                (UISets::RenderUI.after(SimpleSubsecondSystemSet::UpdateFunctionPtrs),),
            )
            .add_systems(PreUpdate, render_ui().in_set(UISets::RenderUI))
            .add_systems(Update, render_ui().before(EditBindingSet))
            .add_systems(
                PostUpdate,
                (
                    rare_change_detection,
                    base_change_detection,
                    list_change_detection,
                    //update_heirarchy,
                    event_detection,
                    //propogate_forms,
                    //process_form_on_submit,
                    //process_responsive_elements,
                    remove_detection,
                )
                    .chain()
                    // Publish bound visibility and reconciled rows to the DOM in
                    // this frame, after Flux has applied their deferred commands.
                    .after(BindingGraphSet)
                    .after(process_reactive_lists)
                    .after(process_reactive_maps)
                    .after(LazyViewSet),
            )
            // After the base pass, which creates (or re-tags) the elements.
            .add_systems(PostUpdate, (apply_style_classes, apply_alt_text, attach_reorder_lists).after(remove_detection))
            // Before the app's Update systems, so they see the new order at once.
            .add_systems(PreUpdate, process_reorders)
            .add_systems(Last, order_lists)
            .add_observer(update_heirarchy)
            .add_observer(on_style_class)
            //.add_systems(PostStartup, route_detection)
            .add_systems(Startup, setup);
    }
}

/// Classes are the web page's. Flux has the other systems' stand-ins.
#[cfg(not(target_arch = "wasm32"))]
fn apply_style_classes() {}

pub fn render_ui()
-> impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, ()> {
    (
        update_route,
        route_detection,
        mount_visible_views,
        on_show_detection,
        base_change_detection,
        // With the elements, before anything is measured: styles that come
        // later would fade in from the browser's own.
        apply_style_classes,
        list_change_detection,
        //update_heirarchy,

        //taby_client::network_detection,
        //update_route,
        //route_detection,
        //on_show_detection,
        event_detection,
        base_change_detection,
        apply_style_classes,
        list_change_detection,
        // TODO: Handle recursive updating better--currently just reruns basic updates afterwards
        // May modify width and heights of elements based on other elements updated
        process_responsive_elements,
        //taby_client::process,
        //main_view::process,
        //process_search_input,
        //process_sliders,
        //propogate_forms,
        process_form_on_submit,
        //base_change_detection,
        remove_detection,
    )
        .chain()
}
