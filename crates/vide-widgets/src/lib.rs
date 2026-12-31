//! Built-in widgets for Vide.
//!
//! Applications use these through the `vide` crate. Each widget implements
//! the same [`Widget`](vide_core::Widget) trait available to custom widgets.
//!
//! ```
//! use vide_core::prelude::*;
//! use vide_widgets::{ButtonExt, button, text};
//!
//! let ui = column()
//!     .child(text("Welcome").font_size(24).bold())
//!     .child(button("Continue").primary().on_click(|_| println!("clicked")));
//! ```

#![forbid(unsafe_code)]

mod button;
mod text;

pub use button::{Button, ButtonExt, button};
pub use text::{Text, TextExt, rich_text, text};
