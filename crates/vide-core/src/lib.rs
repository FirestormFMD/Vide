//! The retained core of Vide: widget tree, signals, events, focus, layout and animation.
//!
//! Applications use these types through the `vide` crate. This crate knows
//! nothing about windows or GPUs: a [`Ui`] takes [`InputEvent`]s and produces
//! a [`DisplayList`](vide_scene::DisplayList).
//!
//! ```
//! use vide_core::prelude::*;
//! use vide_core::{InputEvent, Key, Ui, UiConfig};
//!
//! let mut ui = Ui::new(UiConfig::default(), |cx| {
//!     let wide = cx.signal(false);
//!     column().child(
//!         row()
//!             .id("bar")
//!             .size(move || if wide.get() { 200 } else { 100 }, 20)
//!             .on_click(move |_| wide.toggle()),
//!     )
//! });
//! ui.frame();
//! for key in [Key::Tab, Key::Enter] {
//!     ui.dispatch(InputEvent::KeyDown { key, repeat: false });
//! }
//! ui.frame();
//! assert_eq!(ui.focused().unwrap().bounds.width, 200.0);
//! ```

#![forbid(unsafe_code)]

mod animation;
mod chrome;
mod clipboard;
mod cx;
mod dispatch;
mod element;
mod event;
mod handle;
mod layout;
mod overlay;
mod prop;
mod reactive;
mod style;
mod tasks;
mod theme;
mod tree;
mod ui;
mod widget;

pub use animation::{AnimationHandle, Timeline, Transition};
pub use chrome::{
    ChromeCapabilities, Decorations, RESIZE_BORDER, RESIZE_OUTSET, ResizeEdge, WindowChrome,
    WindowCommand, WindowControl, WindowShadow, resize_edge,
};
pub use clipboard::{Clipboard, MemoryClipboard};
pub use cx::Cx;
pub use element::{
    AnyElement, Element, IntoElement, Invalidate, Show, column, component, empty, for_each, grid,
    row, show, spacer, stack,
};
pub use event::{
    ClickEvent, Event, ImeEvent, InputEvent, Key, KeyEvent, Modifiers, ParseShortcutError, Phase,
    PointerButton, PointerEvent, Shortcut, ShortcutConvention, TextInputEvent, WheelEvent,
};
pub use handle::Handle;
pub use overlay::OverlayId;
pub use prop::{IntoProp, IntoValue, Prop};
pub use reactive::{Memo, Signal, untracked};
pub use style::{
    Align, Bevel, Cursor, Insets, Justify, Length, Style, Track, WidgetState, palette, percent,
};
pub use tasks::TaskHandle;
pub use theme::{Breakpoint, ColorScheme, ControlLook, Motion, Theme, ThemePreference};
pub use tree::{FrameStats, WidgetId};
pub use ui::{AccessAction, AccessNode, AccessTree, Ui, UiConfig, WidgetInfo};
pub use vide_anim::{Animatable, Easing, Repeat, Spring, Transform};
pub use widget::{
    Accessibility, Available, Container, EventCx, LayoutCx, MeasureCx, PaintCx, Role, Widget,
    custom,
};

/// The types most interfaces need.
pub mod prelude {
    pub use crate::{
        Align, AnyElement, Container, Cursor, Cx, Element, Handle, Insets, IntoElement, Justify,
        Key, Length, Memo, Role, Shortcut, Signal, Timeline, Track, Transition, column, component,
        empty, for_each, grid, palette, percent, row, show, spacer, stack,
    };
    pub use vide_scene::{Color, Corners, Gradient, Point, Quad, Rect, Shadow, Size};
}
