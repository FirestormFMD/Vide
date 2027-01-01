//! Builders that describe widgets before they join the tree.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::rc::Rc;

use vide_scene::{Brush, Color, Corners, Point, Rect, Shadow};
use vide_text::FontFamily;

use crate::animation::Transition;
use crate::cx::Cx;
use crate::event::{ClickEvent, Event, KeyEvent, Phase, PointerEvent, Shortcut, WheelEvent};
use crate::handle::Handle;
use crate::prop::{IntoProp, Prop};
use crate::reactive::{self, ScopeKey, Signal};
use crate::style::{
    Align, Cursor, Flow, Insets, Justify, LayoutStyle, Length, StyleOverrides, Track, nonneg, sane,
};
use crate::tree::{COMPOSE, LAYOUT, PAINT, STYLE, Shared, WidgetId};
use crate::widget::{Container, EventCx, Role, Widget};

/// How much work a change to a custom widget requires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalidate {
    /// Redraw only.
    Paint,
    /// Resolve the style again.
    Style,
    /// Measure, lay out and redraw.
    Layout,
}

impl Invalidate {
    pub(crate) fn bits(self) -> u8 {
        match self {
            Self::Paint => PAINT,
            Self::Style => STYLE | PAINT,
            Self::Layout => LAYOUT | PAINT,
        }
    }
}

pub(crate) type Binding = Box<dyn FnOnce(&Shared, WidgetId, ScopeKey)>;
pub(crate) type Handler = Box<dyn FnMut(&mut EventCx, &Event)>;
pub(crate) type Builder = Rc<dyn Fn(Cx) -> AnyElement>;
// Re-exported through crate::animation for pending `show` remounts.
pub(crate) type Mount = Box<dyn FnOnce(Shared, WidgetId, ScopeKey)>;

/// Creates a binding that applies each new value of `prop` to the node.
pub(crate) fn binding<T: Clone + PartialEq + 'static>(
    prop: Prop<T>,
    apply: impl Fn(&Shared, WidgetId, T) + 'static,
) -> Binding {
    Box::new(move |tree, id, scope| match prop {
        Prop::Fixed(v) => apply(tree, id, v),
        Prop::Bound(f) => {
            let tree = Rc::downgrade(tree);
            let mut last: Option<T> = None;
            reactive::effect_in(scope, move || {
                let v = f();
                if last.as_ref() == Some(&v) {
                    return;
                }
                last = Some(v.clone());
                if let Some(tree) = tree.upgrade() {
                    apply(&tree, id, v);
                }
            });
        }
    })
}

pub(crate) enum Content {
    Widget(Box<dyn Widget>),
    /// A layout-transparent group filled by `mount`.
    Fragment(Mount),
}

pub(crate) struct Desc {
    pub content: Content,
    pub layout: LayoutStyle,
    pub bindings: Vec<Binding>,
    pub handlers: Vec<(Phase, Handler)>,
    pub shortcuts: Vec<(Shortcut, Box<dyn FnMut()>)>,
    pub children: Vec<AnyElement>,
    pub handle: Option<Rc<std::cell::Cell<Option<WidgetId>>>>,
    pub clickable: bool,
    pub focusable: Option<bool>,
    pub autofocus: bool,
    pub role: Option<Role>,
    pub test_id: Option<String>,
    pub transition: Option<Transition>,
    pub enter: Option<Transition>,
    pub exit: Option<Transition>,
    pub layout_animation: Option<Transition>,
    pub drag_region: bool,
    pub window_control: Option<crate::chrome::WindowControl>,
}

impl Desc {
    fn new(content: Content) -> Self {
        Self {
            content,
            layout: LayoutStyle::default(),
            bindings: Vec::new(),
            handlers: Vec::new(),
            shortcuts: Vec::new(),
            children: Vec::new(),
            handle: None,
            clickable: false,
            focusable: None,
            autofocus: false,
            role: None,
            test_id: None,
            transition: None,
            enter: None,
            exit: None,
            layout_animation: None,
            drag_region: false,
            window_control: None,
        }
    }
}

/// Any widget description, with its type erased.
///
/// Return this from functions that choose between different kinds of widget.
pub struct AnyElement(pub(crate) Box<Desc>);

impl fmt::Debug for AnyElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AnyElement")
    }
}

/// Anything that can be placed in the widget tree.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a widget",
    note = "return an element such as `column()` or `text(\"Hi\")`"
)]
pub trait IntoElement {
    /// Erases the type of this element.
    fn into_element(self) -> AnyElement;
}

impl IntoElement for AnyElement {
    fn into_element(self) -> AnyElement {
        self
    }
}

impl<W: Widget> IntoElement for Element<W> {
    fn into_element(self) -> AnyElement {
        self.into_any()
    }
}

impl<E: IntoElement> IntoElement for Option<E> {
    fn into_element(self) -> AnyElement {
        match self {
            Some(e) => e.into_element(),
            None => fragment(Vec::new()),
        }
    }
}

impl<E: IntoElement> IntoElement for Vec<E> {
    fn into_element(self) -> AnyElement {
        fragment(self.into_iter().map(IntoElement::into_element).collect())
    }
}

fn fragment(children: Vec<AnyElement>) -> AnyElement {
    let mut desc = Desc::new(Content::Fragment(Box::new(|_, _, _| {})));
    desc.children = children;
    AnyElement(Box::new(desc))
}

/// A widget under construction.
///
/// Functions such as [`column()`] return an `Element`. Chain builder methods
/// to configure it, then pass it to a parent with [`child`](Self::child).
/// Every property accepts a plain value, a signal or a closure; see [`Prop`].
///
/// ```
/// use vide_core::prelude::*;
///
/// let card = column()
///     .padding(16)
///     .gap(8)
///     .width(240)
///     .background(palette::SURFACE)
///     .radius(12)
///     .child(row().height(20).background(palette::ACCENT));
/// ```
pub struct Element<W: Widget = Container> {
    widget: W,
    desc: Box<Desc>,
}

impl<W: Widget> fmt::Debug for Element<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Element<{}>", std::any::type_name::<W>())
    }
}

fn layout_binding<T: Clone + PartialEq + 'static>(
    prop: Prop<T>,
    set: impl Fn(&mut LayoutStyle, T) + 'static,
) -> Binding {
    binding(prop, move |tree, id, v| {
        let mut t = tree.borrow_mut();
        if let Some(n) = t.nodes.get_mut(id.key) {
            set(&mut n.layout, v);
            t.mark(id.key, LAYOUT | PAINT);
        }
    })
}

fn style_binding<T: Clone + PartialEq + 'static>(
    prop: Prop<T>,
    bits: u8,
    set: impl Fn(&mut StyleOverrides, T) + 'static,
) -> Binding {
    binding(prop, move |tree, id, v| {
        let mut t = tree.borrow_mut();
        if let Some(n) = t.nodes.get_mut(id.key) {
            set(&mut n.style, v);
            t.mark(id.key, bits);
        }
    })
}

/// Writes one effect into a stable slot so a bound color or shadow can change
/// without stacking another copy on every update.
fn effect_binding(prop: Prop<Shadow>) -> Binding {
    Box::new(move |tree, id, scope| match prop {
        Prop::Fixed(v) => write_effect(tree, id, &mut None, v),
        Prop::Bound(f) => {
            let tree = Rc::downgrade(tree);
            let mut slot = None;
            reactive::effect_in(scope, move || {
                let v = f();
                if let Some(tree) = tree.upgrade() {
                    write_effect(&tree, id, &mut slot, v);
                }
            });
        }
    })
}

fn write_effect(tree: &Shared, id: WidgetId, slot: &mut Option<usize>, shadow: Shadow) {
    let mut t = tree.borrow_mut();
    if let Some(n) = t.nodes.get_mut(id.key) {
        let effects = n.style.effects.get_or_insert_with(Vec::new);
        match *slot {
            Some(i) if i < effects.len() => effects[i] = shadow,
            _ => {
                *slot = Some(effects.len());
                effects.push(shadow);
            }
        }
        t.mark(id.key, STYLE | PAINT);
    }
}

macro_rules! layout_props {
    ($($(#[$m:meta])* $name:ident: $t:ty => |$l:ident, $v:ident| $body:expr;)*) => {
        $(
            $(#[$m])*
            pub fn $name<M>(self, value: impl IntoProp<$t, M>) -> Self {
                self.push(layout_binding(value.into_prop(), |$l, $v| $body))
            }
        )*
    };
}

macro_rules! style_props {
    ($($(#[$m:meta])* $name:ident: $t:ty => $bits:expr, |$s:ident, $v:ident| $body:expr;)*) => {
        $(
            $(#[$m])*
            pub fn $name<M>(self, value: impl IntoProp<$t, M>) -> Self {
                self.push(style_binding(value.into_prop(), $bits, |$s, $v| $body))
            }
        )*
    };
}

macro_rules! handlers {
    ($($(#[$m:meta])* $name:ident($variant:ident, $t:ty);)*) => {
        $(
            $(#[$m])*
            pub fn $name(self, mut f: impl FnMut(&$t) + 'static) -> Self {
                self.on_event(move |_, e| {
                    if let Event::$variant(e) = e {
                        f(e);
                    }
                })
            }
        )*
    };
}

impl<W: Widget> Element<W> {
    /// Wraps a widget so it can be configured and placed in the tree.
    pub fn new(widget: W) -> Self {
        Self {
            widget,
            desc: Box::new(Desc::new(Content::Widget(Box::new(Container)))),
        }
    }

    /// Erases the widget type.
    pub fn into_any(mut self) -> AnyElement {
        self.desc.content = Content::Widget(Box::new(self.widget));
        AnyElement(self.desc)
    }

    fn push(mut self, b: Binding) -> Self {
        self.desc.bindings.push(b);
        self
    }

    /// Connects a property to a field of a custom widget.
    ///
    /// Fixed values apply immediately. Bound values apply whenever they
    /// change and then invalidate the widget as `invalidate` says.
    pub fn bind<T: Clone + PartialEq + 'static>(
        mut self,
        prop: Prop<T>,
        invalidate: Invalidate,
        set: impl Fn(&mut W, T) + 'static,
    ) -> Self {
        match prop {
            Prop::Fixed(v) => {
                set(&mut self.widget, v);
                self
            }
            bound => self.push(binding(bound, move |tree, id, v| {
                crate::tree::with_widget::<W, _>(tree, id.key, invalidate.bits(), |w| set(w, v));
            })),
        }
    }

    /// Adds a child after any existing children.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.desc.children.push(child.into_element());
        self
    }

    /// Adds several children.
    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.desc
            .children
            .extend(children.into_iter().map(IntoElement::into_element));
        self
    }

    /// Attaches a [`Handle`] for changing this widget later.
    pub fn handle(mut self, handle: &Handle<W>) -> Self {
        self.desc.handle = Some(handle.slot());
        self
    }

    layout_props! {
        /// Sets the width: a number of pixels, [`percent`](crate::percent) or [`Length::Fill`].
        width: Length => |l, v| l.width = v;
        /// Sets the height: a number of pixels, [`percent`](crate::percent) or [`Length::Fill`].
        height: Length => |l, v| l.height = v;
        /// Sets the minimum width in pixels.
        min_width: f32 => |l, v| l.min_width = Some(nonneg(v));
        /// Sets the minimum height in pixels.
        min_height: f32 => |l, v| l.min_height = Some(nonneg(v));
        /// Sets the maximum width in pixels.
        max_width: f32 => |l, v| l.max_width = Some(nonneg(v));
        /// Sets the maximum height in pixels.
        max_height: f32 => |l, v| l.max_height = Some(nonneg(v));
        /// Sets the space inside the edges. Defaults to zero.
        padding: Insets => |l, v| l.padding = v;
        /// Sets the space outside the edges. Defaults to zero.
        margin: Insets => |l, v| l.margin = v;
        /// Sets the space between children. Defaults to zero.
        gap: f32 => |l, v| l.gap = (nonneg(v), nonneg(v));
        /// Aligns children across the container. Defaults to [`Align::Stretch`].
        align: Align => |l, v| l.align = Some(v);
        /// Overrides the parent's alignment for this widget.
        align_self: Align => |l, v| l.align_self = Some(v);
        /// Spreads children along a row or column. Defaults to [`Justify::Start`].
        justify: Justify => |l, v| l.justify = v;
        /// Sets this widget's share of spare space in a row or column.
        grow: f32 => |l, v| l.grow = nonneg(v);
        /// Sets how readily this widget shrinks when space is short. Defaults
        /// to 0 for widgets with a fixed size and 1 otherwise.
        shrink: f32 => |l, v| l.shrink = Some(nonneg(v));
        /// Lets children of a row or column wrap onto more lines.
        wrap: bool => |l, v| l.wrap = v;
        /// Keeps width divided by height at this ratio.
        aspect_ratio: f32 => |l, v| l.aspect_ratio = (v.is_finite() && v > 0.0).then_some(v);
        /// Makes this widget span several columns of its parent grid.
        column_span: u16 => |l, v| l.column_span = v.clamp(1, 1000);
        /// Makes this widget span several rows of its parent grid.
        row_span: u16 => |l, v| l.row_span = v.clamp(1, 1000);
        /// Hides the widget and removes it from layout while `true`.
        hidden: bool => |l, v| l.hidden = v;
        /// Clips overflow and scrolls with the wheel or touchpad.
        scroll: bool => |l, v| {
            l.scroll = v;
        };
    }

    /// Sets both width and height.
    pub fn size<M1, M2>(
        self,
        width: impl IntoProp<Length, M1>,
        height: impl IntoProp<Length, M2>,
    ) -> Self {
        self.width(width).height(height)
    }

    /// Fills the parent in both directions.
    pub fn fill(self) -> Self {
        self.size(Length::Fill, Length::Fill)
    }

    /// Centers children in both directions.
    pub fn center(self) -> Self {
        self.align(Align::Center).justify(Justify::Center)
    }

    /// Places this widget at a fixed cell of its parent grid, counting from 0.
    pub fn cell(mut self, column: u16, row: u16) -> Self {
        self.desc.layout.cell = Some((column.min(1000), row.min(1000)));
        self
    }

    /// Takes this widget out of the flow and places it at a fixed offset
    /// from its parent's top-left corner.
    pub fn absolute<M>(self, position: impl IntoProp<Point, M>) -> Self {
        self.push(layout_binding(position.into_prop(), |l, v| {
            l.absolute = Some(Point::new(sane(v.x), sane(v.y)));
        }))
    }

    style_props! {
        /// Fills the background with a color or gradient.
        background: Brush => STYLE, |s, v| s.background = Some(v);
        /// Fills the background while the pointer is over the widget.
        hover_background: Brush => STYLE, |s, v| s.hover_background = Some(v);
        /// Rounds the corners.
        radius: Corners => STYLE, |s, v| s.corners = Some(v);
        /// Casts a shadow. The shadow's rectangle is replaced by the widget's.
        shadow: Shadow => STYLE, |s, v| s.shadow = Some(v);
        /// Draws classic raised or sunken edges.
        bevel: crate::style::Bevel => STYLE, |s, v| s.bevel = Some(v);
        /// Draws a glass highlight across the top of the widget.
        shine: crate::style::Shine => STYLE, |s, v| s.shine = Some(v);
        /// Sets the text color for this widget and its descendants.
        color: Color => STYLE, |s, v| s.text_color = Some(v);
        /// Sets the font size for this widget and its descendants.
        font_size: f32 => STYLE, |s, v| s.font_size = Some(v);
        /// Sets the font weight, from 100 to 900, for this widget and its descendants.
        font_weight: u16 => STYLE, |s, v| s.font_weight = Some(v);
        /// Sets the font family for this widget and its descendants.
        font_family: FontFamily => STYLE, |s, v| s.font_family = Some(v);
    }

    /// Adds another shadow, glow or inset effect. The rectangle comes from the widget.
    pub fn effect<M>(self, shadow: impl IntoProp<Shadow, M>) -> Self {
        self.push(effect_binding(shadow.into_prop()))
    }

    /// Casts a colored outer glow with no offset.
    pub fn glow<M>(self, color: impl IntoProp<Color, M>) -> Self {
        self.push(effect_binding(
            color
                .into_prop()
                .map(|c| Shadow::glow(Rect::new(0.0, 0.0, 0.0, 0.0), c)),
        ))
    }

    /// Draws a soft shadow inside the widget.
    pub fn inner_shadow<M>(self, color: impl IntoProp<Color, M>) -> Self {
        self.push(effect_binding(
            color
                .into_prop()
                .map(|c| Shadow::inner(Rect::new(0.0, 0.0, 0.0, 0.0), c)),
        ))
    }

    /// Draws a colored glow inside the widget.
    pub fn inner_glow<M>(self, color: impl IntoProp<Color, M>) -> Self {
        self.push(effect_binding(
            color
                .into_prop()
                .map(|c| Shadow::inner_glow(Rect::new(0.0, 0.0, 0.0, 0.0), c)),
        ))
    }

    /// Fades this widget and its descendants, from 0 (invisible) to 1.
    pub fn opacity<M>(self, opacity: impl IntoProp<f32, M>) -> Self {
        self.push(binding(opacity.into_prop(), |tree, id, v| {
            crate::animation::set_opacity(tree, id, v);
        }))
    }

    /// Shifts this widget visually without affecting layout.
    pub fn offset<M>(self, offset: impl IntoProp<Point, M>) -> Self {
        self.push(binding(offset.into_prop(), |tree, id, v| {
            crate::animation::set_offset(tree, id, v);
        }))
    }

    /// Animates opacity, offset and style changes on this widget.
    ///
    /// Hover, press and focus restyles also follow this transition.
    pub fn transition(mut self, transition: Transition) -> Self {
        self.desc.transition = Some(transition);
        self
    }

    /// Fades the widget in when it is mounted.
    pub fn enter(mut self, transition: Transition) -> Self {
        self.desc.enter = Some(transition);
        self
    }

    /// Fades the widget out before it is removed.
    pub fn exit(mut self, transition: Transition) -> Self {
        self.desc.exit = Some(transition);
        self
    }

    /// Moves this widget, and descendants that do not set their own, to new
    /// layout positions after a relayout.
    pub fn layout_animation(mut self, transition: Transition) -> Self {
        self.desc.layout_animation = Some(transition);
        self
    }

    /// Draws a border inside the edges.
    pub fn border<M1, M2>(
        self,
        width: impl IntoProp<f32, M1>,
        color: impl IntoProp<Color, M2>,
    ) -> Self {
        let color = color.into_prop();
        self.push(style_binding(width.into_prop(), STYLE, move |s, width| {
            let color = match &s.border {
                Some((_, color)) => *color,
                None => Color::TRANSPARENT,
            };
            s.border = Some((nonneg(width), color));
        }))
        .push(style_binding(color, STYLE, |s, color| {
            let width = s.border.map_or(0.0, |(width, _)| width);
            s.border = Some((width, color));
        }))
    }

    /// Sets the font weight to 700.
    pub fn bold(self) -> Self {
        self.font_weight(700)
    }

    /// Hides content that extends outside this widget.
    pub fn clip(self) -> Self {
        self.push(style_binding(
            Prop::Fixed(true),
            LAYOUT | COMPOSE,
            |s, v| {
                s.clip = v;
            },
        ))
    }

    /// Marks this widget as a window drag region.
    ///
    /// Clicks on interactive children still reach those children. A press on
    /// the empty part of the region starts a window move when the window uses
    /// integrated or custom decorations.
    pub fn drag_region(mut self) -> Self {
        self.desc.drag_region = true;
        self
    }

    /// Makes this widget a minimize, maximize or close control.
    pub fn window_control(mut self, control: crate::chrome::WindowControl) -> Self {
        self.desc.window_control = Some(control);
        self.desc.clickable = true;
        self
    }

    /// Marks this overlay as modal, so Tab stays inside it.
    pub fn modal(self) -> Self {
        self.push(binding(Prop::Fixed(true), |tree, id, _| {
            let mut t = tree.borrow_mut();
            if let Some(n) = t.nodes.get_mut(id.key) {
                n.modal = true;
                t.modal = Some(id.key);
            }
        }))
    }

    /// Lets pointer hits pass through unless a child is hit.
    pub fn passthrough(self) -> Self {
        self.push(binding(Prop::Fixed(true), |tree, id, _| {
            if let Some(n) = tree.borrow_mut().nodes.get_mut(id.key) {
                n.passthrough = true;
            }
        }))
    }

    /// Marks the widget as the selected item in a group.
    pub fn selected<M>(self, selected: impl IntoProp<bool, M>) -> Self {
        self.push(binding(selected.into_prop(), |tree, id, v| {
            let mut t = tree.borrow_mut();
            if let Some(n) = t.nodes.get_mut(id.key)
                && n.state.selected != v
            {
                n.state.selected = v;
                t.mark(id.key, STYLE | PAINT);
            }
        }))
    }

    /// Enables or disables the widget and its descendants. Disabled widgets
    /// ignore input and cannot take focus.
    pub fn enabled<M>(self, enabled: impl IntoProp<bool, M>) -> Self {
        self.push(binding(enabled.into_prop(), |tree, id, v| {
            tree.borrow_mut().set_enabled(id.key, v);
        }))
    }

    /// Sets the pointer shape over this widget.
    pub fn cursor<M>(self, cursor: impl IntoProp<Cursor, M>) -> Self {
        self.push(binding(cursor.into_prop(), |tree, id, v| {
            let mut t = tree.borrow_mut();
            if let Some(n) = t.nodes.get_mut(id.key) {
                n.cursor = Some(v);
                t.mark(id.key, COMPOSE);
            }
        }))
    }

    /// Sets whether the widget can take keyboard focus.
    pub fn focusable(mut self, focusable: bool) -> Self {
        self.desc.focusable = Some(focusable);
        self
    }

    /// Gives this widget keyboard focus when it appears.
    pub fn autofocus(mut self) -> Self {
        self.desc.autofocus = true;
        self
    }

    /// Sets the role reported to assistive technology and tests.
    pub fn role(mut self, role: Role) -> Self {
        self.desc.role = Some(role);
        self
    }

    /// Sets the accessible name, which tests can also search for.
    pub fn label<M>(self, label: impl IntoProp<String, M>) -> Self {
        self.push(binding(label.into_prop(), |tree, id, v| {
            if let Some(n) = tree.borrow_mut().nodes.get_mut(id.key) {
                n.label = Some(v);
            }
        }))
    }

    /// Names this widget so tests can find it with `by_id`.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.desc.test_id = Some(id.into());
        self
    }

    /// Handles any event on its way from the target up to the root.
    pub fn on_event(mut self, f: impl FnMut(&mut EventCx, &Event) + 'static) -> Self {
        self.desc.handlers.push((Phase::Bubble, Box::new(f)));
        self
    }

    /// Handles any event on its way from the root down to the target,
    /// before descendants see it.
    pub fn on_event_capture(mut self, f: impl FnMut(&mut EventCx, &Event) + 'static) -> Self {
        self.desc.handlers.push((Phase::Capture, Box::new(f)));
        self
    }

    /// Runs `f` when the widget is clicked, or activated with Enter or Space
    /// while focused. Makes the widget focusable.
    pub fn on_click(mut self, mut f: impl FnMut(&ClickEvent) + 'static) -> Self {
        self.desc.clickable = true;
        self.on_event(move |cx, e| {
            if let Event::Click(e) = e {
                cx.stop_propagation();
                f(e);
            }
        })
    }

    handlers! {
        /// Runs `f` when a pointer button goes down on the widget.
        on_pointer_down(PointerDown, PointerEvent);
        /// Runs `f` when a pointer button goes up.
        on_pointer_up(PointerUp, PointerEvent);
        /// Runs `f` when the pointer moves over the widget.
        on_pointer_move(PointerMove, PointerEvent);
        /// Runs `f` when the wheel or touchpad scrolls over the widget.
        on_wheel(Wheel, WheelEvent);
        /// Runs `f` when a key goes down while this widget or a descendant
        /// has focus.
        on_key_down(KeyDown, KeyEvent);
        /// Runs `f` when a key goes up while this widget or a descendant has focus.
        on_key_up(KeyUp, KeyEvent);
    }

    /// Runs `f` with `true` when the pointer enters and `false` when it leaves.
    pub fn on_hover(self, mut f: impl FnMut(bool) + 'static) -> Self {
        self.on_event(move |_, e| match e {
            Event::PointerEnter => f(true),
            Event::PointerLeave => f(false),
            _ => {}
        })
    }

    /// Runs `f` with `true` when the widget gains focus and `false` when it loses it.
    pub fn on_focus(self, mut f: impl FnMut(bool) + 'static) -> Self {
        self.on_event(move |_, e| match e {
            Event::FocusGained => f(true),
            Event::FocusLost => f(false),
            _ => {}
        })
    }

    /// Runs `f` when `shortcut` is pressed.
    ///
    /// A shortcut on the root widget works anywhere in the window. On other
    /// widgets it works while focus is inside that widget.
    pub fn shortcut(mut self, shortcut: Shortcut, f: impl FnMut() + 'static) -> Self {
        self.desc.shortcuts.push((shortcut, Box::new(f)));
        self
    }
}

impl Element<Container> {
    fn flow(flow: Flow) -> Self {
        let mut e = Self::new(Container);
        e.desc.layout.flow = flow;
        e
    }

    /// Sets the columns of a grid.
    pub fn columns<M>(self, tracks: impl IntoProp<Vec<Track>, M>) -> Self {
        self.push(layout_binding(tracks.into_prop(), |l, v| l.columns = v))
    }

    /// Sets the rows of a grid. Extra rows fit their content.
    pub fn rows<M>(self, tracks: impl IntoProp<Vec<Track>, M>) -> Self {
        self.push(layout_binding(tracks.into_prop(), |l, v| l.rows = v))
    }

    /// Fits as many equal grid columns as possible, each at least
    /// `min_width` pixels wide.
    pub fn auto_columns<M>(self, min_width: impl IntoProp<f32, M>) -> Self {
        self.push(layout_binding(min_width.into_prop(), |l, v| {
            l.auto_fill = Some(nonneg(v).max(1.0));
        }))
    }
}

/// Lays children out left to right.
pub fn row() -> Element<Container> {
    Element::flow(Flow::Row)
}

/// Lays children out top to bottom.
pub fn column() -> Element<Container> {
    Element::flow(Flow::Column)
}

/// Lays children out in a grid. Describe columns with
/// [`Element::columns`] or [`Element::auto_columns`].
///
/// ```
/// use vide_core::prelude::*;
///
/// let board = grid()
///     .columns([Track::Fr(1.0); 3])
///     .gap(8)
///     .children((0..9).map(|_| column().height(60).background(palette::RAISED)));
/// ```
pub fn grid() -> Element<Container> {
    Element::flow(Flow::Grid)
}

/// Lays children on top of each other, later ones in front.
pub fn stack() -> Element<Container> {
    Element::flow(Flow::Stack)
}

/// Empty space that pushes its siblings apart.
pub fn spacer() -> Element<Container> {
    column().grow(1)
}

/// An element that takes no space and draws nothing.
pub fn empty() -> AnyElement {
    fragment(Vec::new())
}

/// Builds content lazily, with its own [`Cx`].
///
/// Use this for reusable components whose signals should be freed together
/// with their widgets.
///
/// ```
/// use vide_core::prelude::*;
///
/// fn panel() -> AnyElement {
///     component(|cx| {
///         let open = cx.signal(true);
///         column().hidden(move || !open.get())
///     })
/// }
/// ```
pub fn component<E: IntoElement>(build: impl FnOnce(Cx) -> E + 'static) -> AnyElement {
    dynamic(move |tree, id, scope| {
        let child = Cx::build(scope, build);
        crate::tree::mount(&tree, id, child);
    })
}

fn dynamic(mount: impl FnOnce(Shared, WidgetId, ScopeKey) + 'static) -> AnyElement {
    AnyElement(Box::new(Desc::new(Content::Fragment(Box::new(mount)))))
}

/// Content shown only while a condition holds. Created by [`show`].
pub struct Show {
    condition: Prop<bool>,
    then: Builder,
    otherwise: Option<Builder>,
}

impl fmt::Debug for Show {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Show")
    }
}

/// Shows content while `condition` is true.
///
/// The content is built each time the condition turns true and removed when
/// it turns false. To keep state while hidden, use [`Element::hidden`].
///
/// ```
/// use vide_core::prelude::*;
///
/// let cx = Cx::new();
/// let open = cx.signal(false);
/// let details = show(open, |_| column().height(100))
///     .otherwise(|_| column().height(20));
/// ```
pub fn show<M, E: IntoElement>(
    condition: impl IntoProp<bool, M>,
    build: impl Fn(Cx) -> E + 'static,
) -> Show {
    Show {
        condition: condition.into_prop(),
        then: Rc::new(move |cx| build(cx).into_element()),
        otherwise: None,
    }
}

impl Show {
    /// Content to show while the condition is false.
    pub fn otherwise<E: IntoElement>(mut self, build: impl Fn(Cx) -> E + 'static) -> Self {
        self.otherwise = Some(Rc::new(move |cx| build(cx).into_element()));
        self
    }
}

impl IntoElement for Show {
    fn into_element(self) -> AnyElement {
        dynamic(move |tree, id, scope| {
            let weak = Rc::downgrade(&tree);
            let Self {
                condition,
                then,
                otherwise,
            } = self;
            let mut last = None;
            reactive::effect_in(scope, move || {
                let now = condition.get();
                if last == Some(now) {
                    return;
                }
                last = Some(now);
                let Some(tree) = weak.upgrade() else { return };
                let children = tree
                    .borrow()
                    .nodes
                    .get(id.key)
                    .map(|n| n.children.clone())
                    .unwrap_or_default();
                let mut waiting = false;
                for child in children {
                    if crate::animation::begin_exit(&tree, child) {
                        waiting = true;
                    } else {
                        crate::tree::remove(&tree, child);
                    }
                }
                if waiting {
                    crate::animation::queue_show(
                        &tree,
                        crate::animation::PendingShow {
                            parent: id.key,
                            show: now,
                            then: then.clone(),
                            otherwise: otherwise.clone(),
                        },
                    );
                } else {
                    let branch = if now { Some(&then) } else { otherwise.as_ref() };
                    if let Some(branch) = branch {
                        crate::tree::mount_scoped(&tree, id.key, |cx| branch(cx));
                    }
                }
            });
        })
    }
}

/// Builds one child per item of a list and keeps them in sync.
///
/// `key` identifies each item. When the list changes, items whose key
/// survives keep their widgets and state, and receive the new value through
/// the [`Signal`] passed to `build`. Keys should be unique; later duplicates
/// are ignored.
///
/// The children take part directly in the parent's layout.
///
/// ```
/// use vide_core::prelude::*;
///
/// let cx = Cx::new();
/// let bars = cx.signal(vec![(1, 40.0_f32), (2, 80.0)]);
/// let chart = row().child(for_each(
///     bars,
///     |bar| bar.0,
///     |_cx, bar| column().width(10).height(move || bar.get().1),
/// ));
/// ```
pub fn for_each<T, K, M, E>(
    items: impl IntoProp<Vec<T>, M>,
    key: impl Fn(&T) -> K + 'static,
    build: impl Fn(Cx, Signal<T>) -> E + 'static,
) -> AnyElement
where
    T: Clone + PartialEq + 'static,
    K: Eq + Hash + Clone + 'static,
    E: IntoElement,
{
    let items = items.into_prop();
    dynamic(move |tree, id, scope| {
        let weak = Rc::downgrade(&tree);
        let mut live: HashMap<K, (crate::tree::Key, Signal<T>)> = HashMap::new();
        reactive::effect_in(scope, move || {
            let list = items.get();
            let Some(tree) = weak.upgrade() else { return };
            reactive::untracked(|| {
                let mut next = HashMap::with_capacity(list.len());
                let mut order = Vec::with_capacity(list.len());
                for item in list {
                    let k = key(&item);
                    if next.contains_key(&k) {
                        tracing::warn!("for_each ignored an item with a duplicate key");
                        continue;
                    }
                    let entry = match live.remove(&k) {
                        Some((node, signal)) if tree.borrow().nodes.contains_key(node) => {
                            signal.set_if_changed(item);
                            (node, signal)
                        }
                        _ => {
                            let mut made = None;
                            let node = crate::tree::mount_scoped(&tree, id.key, |cx| {
                                let signal = cx.signal(item);
                                made = Some(signal);
                                build(cx, signal).into_element()
                            });
                            let (Some(node), Some(signal)) = (node, made) else {
                                continue;
                            };
                            (node, signal)
                        }
                    };
                    order.push(entry.0);
                    next.insert(k, entry);
                }
                for (_, (node, _)) in live.drain() {
                    crate::animation::remove_or_exit(&tree, node);
                }
                live = next;
                tree.borrow_mut().reorder(id.key, order);
            });
        });
    })
}

pub(crate) fn downcast<W: Widget>(w: &mut dyn Widget) -> Option<&mut W> {
    (w as &mut dyn Any).downcast_mut()
}
