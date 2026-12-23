#![allow(warnings)]
#![allow(unused)]

mod layout;
pub mod reorder;

#[cfg(all(not(target_arch = "xtensa"), feature = "bevy"))]
pub mod element;
#[cfg(all(not(target_arch = "xtensa"), feature = "bevy"))]
pub mod html;

mod platforms;
use std::collections::HashMap;

pub use platforms::*;

#[cfg(not(target_arch = "xtensa"))]
#[cfg(feature = "bevy")]
mod plugin;
#[cfg(not(target_arch = "xtensa"))]
#[cfg(feature = "bevy")]
pub use plugin::*;
