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

mod browser;
mod button;
mod chart;
mod chrome;
mod controls;
mod extras;
mod field;
mod image;
mod layout;
mod model;
mod popups;
mod shell;
mod table;
mod text;
mod video;

pub use browser::{BrowserStatus, browser, html_view};
pub use button::{Button, ButtonExt, button};
pub use chart::{Chart, ChartExt, ChartKind, ChartSeries, bar_chart, line_chart, pie_chart};
pub use chrome::{TitleBar, chrome_shell, title_bar};
pub use controls::{
    CheckBox, Progress, Radio, Slider, SliderExt, Switch, checkbox, icon_button, progress, radio,
    radio_group, slider, switch,
};
pub use extras::{
    Date, TreeNode, accordion, banner, breadcrumbs, combo_box, date_picker, drop_target,
    number_field, pagination, spinner, toast, tree_view,
};
pub use field::{TextField, TextFieldExt, text_area, text_field};
pub use image::{ImageAlign, ImageExt, ImageStatus, ImageView, ObjectFit, image, load_image};
pub use layout::{ScrollView, Tab, VirtualList, scroll_view, split_pane, tab, tabs, virtual_list};
pub use model::{ModelExt, ModelProjection, ModelView, model_cube, model_file, model_view};
pub use popups::{MenuItem, context_menu, dialog, dropdown, menu, tooltip};
pub use shell::{badge, card, group_box, menu_bar, separator, status_bar, toolbar};
pub use table::{DataColumn, DataTable, TableColumn, TableRows, TableSort, data_table, table};
pub use text::{Text, TextExt, rich_text, text};
pub use vide_3d::OrthoView;
pub use video::{Video, VideoExt, video, video_player, video_player_with, video_with};

/// Corner radius for a painted control.
///
/// The Pixel theme sets every radius to zero, and controls follow that so
/// the window stays square. Other themes keep the control's usual radius.
pub(crate) fn control_radius(theme: vide_core::Theme, fallback: f32) -> f32 {
    if theme.radii.md <= 0.0 { 0.0 } else { fallback }
}
