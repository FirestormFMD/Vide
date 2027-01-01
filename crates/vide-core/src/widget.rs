//! The [`Widget`] trait and the contexts passed to its hooks.

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use vide_scene::{
    Brush, Color, Corners, DisplayList, DrawCommand, ImageDraw, Point, Quad, Rect, Shadow, Size,
    VideoDraw, ViewportDraw,
};
use vide_text::{RichText, TextLayout, TextOptions, TextStyle, TextSystem};

use crate::element::Element;
use crate::event::{Event, Phase};
use crate::style::{Cursor, Style, WidgetState};
use crate::tree::WidgetId;

/// A building block of the interface.
///
/// Built-in widgets implement this same trait. Every hook has a default, so
/// implement only what you need. Wrap an instance with [`Element::new`].
///
/// The core draws the background, border, shadow and focus ring, and lays
/// out children with flexbox or grid. A widget without children chooses its
/// own size in [`measure`](Self::measure).
///
/// ```
/// use vide_core::prelude::*;
/// use vide_core::{Accessibility, Event, EventCx, MeasureCx, PaintCx, Widget};
///
/// struct Swatch(Color);
///
/// impl Widget for Swatch {
///     fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
///         Size::new(32.0, 32.0)
///     }
///     fn paint(&mut self, cx: &mut PaintCx<'_>) {
///         cx.quad(Quad::new(cx.bounds(), self.0).radius(6.0));
///     }
///     fn event(&mut self, cx: &mut EventCx, event: &Event) {
///         if let Event::Click(_) = event {
///             self.0 = Color::WHITE;
///             cx.request_paint();
///         }
///     }
///     fn accessibility(&self, info: &mut Accessibility) {
///         info.role = Role::Image;
///         info.label = "Swatch".into();
///     }
/// }
///
/// let swatch = Element::new(Swatch(Color::BLACK));
/// ```
pub trait Widget: Any {
    /// Returns the size of the content, excluding padding.
    ///
    /// Called only for widgets without children. May be called several
    /// times per layout with different constraints.
    fn measure(&mut self, _cx: &mut MeasureCx<'_>) -> Size {
        Size::default()
    }

    /// Sets default appearance for the current interaction state.
    ///
    /// `style` arrives holding the text settings inherited from the parent.
    /// Values the application sets on the element override these.
    fn style(&self, _state: WidgetState, _style: &mut Style) {}

    /// Draws the content, above the background and below any children.
    fn paint(&mut self, _cx: &mut PaintCx<'_>) {}

    /// Handles an event during the bubble phase.
    fn event(&mut self, _cx: &mut EventCx, _event: &Event) {}

    /// Describes the widget for assistive technology and tests.
    fn accessibility(&self, _info: &mut Accessibility) {}

    /// Whether the widget can take keyboard focus by default.
    fn focusable(&self) -> bool {
        false
    }

    /// Whether Enter and Space activate the focused widget as a click.
    fn clickable(&self) -> bool {
        false
    }

    /// Whether the widget stretches across its parent when the parent uses
    /// [`Align::Stretch`](crate::Align::Stretch). Controls such as buttons
    /// return `false` to keep their natural size. Defaults to `true`.
    fn stretches(&self) -> bool {
        true
    }

    /// The pointer shape over this widget.
    fn cursor(&self) -> Option<Cursor> {
        None
    }

    /// Whether this widget wants text input and IME while focused.
    fn wants_ime(&self) -> bool {
        false
    }

    /// Caret rectangle in window coordinates, used to place the IME popup.
    fn ime_area(&self) -> Option<vide_scene::Rect> {
        None
    }

    /// Called after layout with the widget's bounds. Scroll views use this
    /// to record content size.
    fn after_layout(&mut self, _cx: &mut LayoutCx<'_>) {}

    /// Called once after the widget is mounted.
    ///
    /// `cx` belongs to this widget, so timers and background work started
    /// here stop when the widget is removed.
    fn mounted(&mut self, _cx: &crate::Cx) {}
}

/// Context for [`Widget::after_layout`].
pub struct LayoutCx<'a> {
    pub(crate) bounds: vide_scene::Rect,
    pub(crate) content: vide_scene::Rect,
    pub(crate) content_size: vide_scene::Size,
    pub(crate) scroll: &'a mut vide_scene::Point,
}

impl fmt::Debug for LayoutCx<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LayoutCx")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl LayoutCx<'_> {
    /// Outer bounds of the widget.
    pub fn bounds(&self) -> vide_scene::Rect {
        self.bounds
    }

    /// Bounds inside the padding.
    pub fn content(&self) -> vide_scene::Rect {
        self.content
    }

    /// Size of the laid-out children, which may exceed [`content`](Self::content).
    pub fn content_size(&self) -> vide_scene::Size {
        self.content_size
    }

    /// Current scroll offset.
    pub fn scroll(&self) -> vide_scene::Point {
        *self.scroll
    }

    /// Sets the scroll offset. The tree clamps it afterwards.
    pub fn set_scroll(&mut self, scroll: vide_scene::Point) {
        *self.scroll = scroll;
    }
}

/// What kind of thing a widget is, for assistive technology and tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// A plain container with no meaning of its own.
    #[default]
    Generic,
    /// A meaningful group of widgets.
    Group,
    /// Static text.
    Label,
    /// A heading.
    Heading,
    /// A push button.
    Button,
    /// A checkbox or toggle.
    CheckBox,
    /// A switch.
    Switch,
    /// A slider.
    Slider,
    /// A progress indicator.
    ProgressBar,
    /// A list of items.
    List,
    /// One item in a list.
    ListItem,
    /// An image.
    Image,
    /// A text input.
    TextInput,
    /// A multi-line text input.
    TextArea,
    /// One option in a radio group.
    Radio,
    /// A group of radio buttons.
    RadioGroup,
    /// A drop-down list.
    ComboBox,
    /// A menu.
    Menu,
    /// One item in a menu.
    MenuItem,
    /// A modal dialog.
    Dialog,
    /// A list of tabs.
    TabList,
    /// One tab.
    Tab,
    /// The panel shown for the selected tab.
    TabPanel,
    /// A scrolling region.
    ScrollView,
    /// A draggable divider between two panes.
    Splitter,
    /// A tooltip.
    Tooltip,
    /// A video surface.
    Video,
    /// A 3D model view.
    Model,
    /// A data table.
    Table,
    /// One row in a table.
    TableRow,
    /// One cell in a table.
    TableCell,
    /// A column header in a table.
    ColumnHeader,
    /// A hierarchical tree.
    Tree,
    /// One item in a tree.
    TreeItem,
    /// A chart.
    Chart,
    /// A web document or browser view.
    WebView,
    /// A date picker.
    DatePicker,
    /// A transient notification.
    Toast,
    /// An indeterminate busy indicator.
    Spinner,
}

/// Semantic information about a widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accessibility {
    /// What kind of widget this is.
    pub role: Role,
    /// The name a screen reader would announce.
    pub label: String,
    /// The current value, for widgets that have one.
    pub value: Option<String>,
    /// Whether a checkable widget is checked.
    pub checked: Option<bool>,
    /// Whether the widget is disabled.
    pub disabled: bool,
    /// Whether a selectable widget is selected.
    pub selected: Option<bool>,
    /// Whether a popup or disclosure is expanded.
    pub expanded: Option<bool>,
    /// Numeric value, for sliders and progress bars.
    pub numeric_value: Option<f64>,
    /// Smallest numeric value.
    pub min_value: Option<f64>,
    /// Largest numeric value.
    pub max_value: Option<f64>,
}

/// Space offered along one axis during measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Available {
    /// This many logical pixels.
    Definite(f32),
    /// As little as the content allows.
    MinContent,
    /// As much as the content wants.
    MaxContent,
}

impl Available {
    /// Returns the number of pixels, if definite.
    pub fn definite(self) -> Option<f32> {
        match self {
            Self::Definite(v) => Some(v),
            _ => None,
        }
    }
}

/// Shared text services.
pub(crate) type SharedText = Rc<RefCell<TextSystem>>;

pub(crate) fn text_style(style: &Style) -> TextStyle {
    TextStyle {
        family: style.font_family.clone(),
        font_size: style.font_size,
        weight: style.font_weight,
        color: style.text_color,
        ..TextStyle::default()
    }
}

/// Context for [`Widget::measure`].
pub struct MeasureCx<'a> {
    pub(crate) width: Available,
    pub(crate) height: Available,
    pub(crate) style: &'a Style,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) scale: f32,
}

impl fmt::Debug for MeasureCx<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MeasureCx")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl MeasureCx<'_> {
    /// Horizontal space offered for the content.
    pub fn width(&self) -> Available {
        self.width
    }

    /// Vertical space offered for the content.
    pub fn height(&self) -> Available {
        self.height
    }

    /// The resolved style.
    pub fn style(&self) -> &Style {
        self.style
    }

    /// The text style derived from the resolved style.
    pub fn text_style(&self) -> TextStyle {
        text_style(self.style)
    }

    /// Physical pixels per logical pixel.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Lays out text at the current scale.
    pub fn layout_text(&mut self, text: &str, style: &TextStyle, o: &TextOptions) -> TextLayout {
        self.text.layout(text, style, o, self.scale)
    }

    /// Lays out rich text at the current scale.
    pub fn layout_rich(&mut self, text: &RichText, o: &TextOptions) -> TextLayout {
        self.text.layout_rich(text, o, self.scale)
    }

    /// Mutable access to the text system, for editors that keep their own layout.
    pub fn text_system(&mut self) -> &mut TextSystem {
        self.text
    }
}

/// Context for [`Widget::paint`]. Coordinates are in window space.
pub struct PaintCx<'a> {
    pub(crate) bounds: Rect,
    pub(crate) content: Rect,
    pub(crate) style: &'a Style,
    pub(crate) state: WidgetState,
    pub(crate) text: &'a mut TextSystem,
    pub(crate) list: &'a mut DisplayList,
}

impl fmt::Debug for PaintCx<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaintCx")
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl PaintCx<'_> {
    /// The widget's outer bounds.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// The bounds inside the padding.
    pub fn content(&self) -> Rect {
        self.content
    }

    /// The resolved style.
    pub fn style(&self) -> &Style {
        self.style
    }

    /// The text style derived from the resolved style.
    pub fn text_style(&self) -> TextStyle {
        text_style(self.style)
    }

    /// The interaction state.
    pub fn state(&self) -> WidgetState {
        self.state
    }

    /// Physical pixels per logical pixel.
    pub fn scale(&self) -> f32 {
        self.list.scale()
    }

    /// Fills a rectangle.
    pub fn fill_rect(&mut self, rect: Rect, fill: impl Into<Brush>) {
        self.list.fill_rect(rect, fill);
    }

    /// Draws a rectangle with rounded corners or a border.
    pub fn quad(&mut self, quad: Quad) {
        self.list.quad(quad);
    }

    /// Draws a shadow. Use [`Shadow::inset`](Shadow::inset) for an inner shadow.
    pub fn shadow(&mut self, shadow: Shadow) {
        self.list.shadow(shadow);
    }

    /// Starts a compositing group.
    pub fn push_layer(&mut self, layer: vide_scene::Layer) {
        self.list.push_layer(layer);
    }

    /// Ends the most recent compositing group.
    pub fn pop_layer(&mut self) {
        self.list.pop_layer();
    }

    /// Draws an image.
    pub fn image(&mut self, image: ImageDraw) {
        self.list.image(image);
    }

    /// Draws a video frame.
    pub fn video(&mut self, video: VideoDraw) {
        self.list.video(video);
    }

    /// Asks the renderer to refresh a 3D viewport texture.
    pub fn viewport(&mut self, viewport: ViewportDraw) {
        self.list.viewport(viewport);
    }

    /// Runs `draw` clipped to a rounded rectangle.
    pub fn clip(&mut self, rect: Rect, corners: impl Into<Corners>, draw: impl FnOnce(&mut Self)) {
        self.list.push_clip(rect, corners);
        draw(self);
        self.list.pop_clip();
    }

    /// Mutable access to the text system, for editors that keep their own layout.
    pub fn text_system(&mut self) -> &mut TextSystem {
        self.text
    }

    /// Draws an editor's text at `origin` in `color`.
    pub fn draw_editor(
        &mut self,
        editor: &mut vide_text::TextEditor,
        origin: impl Into<Point>,
        color: Color,
    ) {
        editor.draw(self.text, origin.into(), color, self.list);
    }

    /// Lays out text at the current scale.
    pub fn layout_text(&mut self, text: &str, style: &TextStyle, o: &TextOptions) -> TextLayout {
        self.text.layout(text, style, o, self.list.scale())
    }

    /// Lays out rich text at the current scale.
    pub fn layout_rich(&mut self, text: &RichText, o: &TextOptions) -> TextLayout {
        self.text.layout_rich(text, o, self.list.scale())
    }

    /// Draws laid-out text.
    pub fn draw_text(&mut self, layout: &TextLayout, origin: impl Into<Point>) {
        self.text.draw(layout, origin, self.list);
    }

    /// Draws laid-out text in a single color.
    pub fn draw_text_colored(
        &mut self,
        layout: &mut TextLayout,
        origin: impl Into<Point>,
        color: Color,
    ) {
        layout.set_color(color);
        self.text.draw(layout, origin, self.list);
    }

    /// Appends a raw draw command. Clip commands are ignored; use
    /// [`clip`](Self::clip) instead.
    pub fn push(&mut self, command: DrawCommand) {
        if !matches!(command, DrawCommand::PushClip(_) | DrawCommand::PopClip) {
            self.list.push(command);
        }
    }
}

/// Context for an event handler.
#[derive(Debug)]
pub struct EventCx {
    pub(crate) target: WidgetId,
    pub(crate) current: WidgetId,
    pub(crate) phase: Phase,
    pub(crate) bounds: Rect,
    pub(crate) state: WidgetState,
    pub(crate) stopped: bool,
    pub(crate) prevented: bool,
    pub(crate) capture: Option<bool>,
    pub(crate) focus: bool,
    pub(crate) dirty: u8,
    pub(crate) text: SharedText,
}

impl EventCx {
    /// The widget the event was aimed at.
    pub fn target(&self) -> WidgetId {
        self.target
    }

    /// The widget whose handler is running.
    pub fn current(&self) -> WidgetId {
        self.current
    }

    /// Whether the event is travelling down or up the tree.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Bounds of the current widget in window coordinates.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Interaction state of the current widget.
    pub fn state(&self) -> WidgetState {
        self.state
    }

    /// Keeps the event from reaching further widgets.
    pub fn stop_propagation(&mut self) {
        self.stopped = true;
    }

    /// Cancels the built-in response, such as moving focus with Tab,
    /// activating with Enter, or running a shortcut.
    pub fn prevent_default(&mut self) {
        self.prevented = true;
    }

    /// Sends all pointer events to this widget until the button is released
    /// or [`release_pointer`](Self::release_pointer) is called.
    pub fn capture_pointer(&mut self) {
        self.capture = Some(true);
    }

    /// Ends pointer capture.
    pub fn release_pointer(&mut self) {
        self.capture = Some(false);
    }

    /// Moves keyboard focus to this widget if it is focusable.
    pub fn request_focus(&mut self) {
        self.focus = true;
    }

    /// Redraws this widget.
    pub fn request_paint(&mut self) {
        self.dirty |= crate::tree::PAINT;
    }

    /// Measures and lays out this widget again.
    pub fn request_layout(&mut self) {
        self.dirty |= crate::tree::LAYOUT | crate::tree::PAINT;
    }

    /// Resolves this widget's style again.
    pub fn request_style(&mut self) {
        self.dirty |= crate::tree::STYLE;
    }

    /// Runs `f` with the window's text system.
    ///
    /// Text fields use this while handling keys, because editing needs to
    /// reshape the text immediately.
    pub fn with_text<R>(&self, f: impl FnOnce(&mut TextSystem) -> R) -> R {
        f(&mut self.text.borrow_mut())
    }
}

/// A plain container. Created by [`row`](crate::row),
/// [`column()`](crate::column), [`grid`](crate::grid) and [`stack`](crate::stack).
#[derive(Debug, Default)]
pub struct Container;

impl Widget for Container {}

/// Creates an element for a custom widget.
pub fn custom<W: Widget>(widget: W) -> Element<W> {
    Element::new(widget)
}
