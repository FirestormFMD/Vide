//! Typed handles for changing widgets directly.

use std::cell::Cell;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

use vide_scene::{Brush, Color, Point, Rect};

use crate::element::{IntoElement, Invalidate};
use crate::style::Length;
use crate::tree::{self, Key, LAYOUT, PAINT, STYLE, Shared, Tree, WidgetId};
use crate::widget::{Container, Widget};

/// A typed reference to one widget in the tree.
///
/// Create a handle, attach it with [`Element::handle`](crate::Element::handle),
/// and use it from event handlers to inspect or change that widget. Handles
/// are cheap to clone. Calls on a handle whose widget was removed, or has not
/// appeared yet, do nothing.
///
/// ```
/// use vide_core::prelude::*;
///
/// let panel = Handle::new();
/// let ui = column()
///     .child(column().height(100).handle(&panel))
///     .child(row().on_click({
///         let panel = panel.clone();
///         move |_| panel.set_hidden(true)
///     }));
/// assert!(!panel.is_mounted());
/// ```
pub struct Handle<W: Widget = Container> {
    slot: Rc<Cell<Option<WidgetId>>>,
    _marker: PhantomData<fn() -> W>,
}

impl<W: Widget> Clone for Handle<W> {
    fn clone(&self) -> Self {
        Self {
            slot: self.slot.clone(),
            _marker: PhantomData,
        }
    }
}

impl<W: Widget> Default for Handle<W> {
    fn default() -> Self {
        Self::new()
    }
}

impl<W: Widget> fmt::Debug for Handle<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Handle").field(&self.slot.get()).finish()
    }
}

impl<W: Widget> Handle<W> {
    /// Creates a handle that is not attached to any widget yet.
    pub fn new() -> Self {
        Self {
            slot: Rc::new(Cell::new(None)),
            _marker: PhantomData,
        }
    }

    pub(crate) fn slot(&self) -> Rc<Cell<Option<WidgetId>>> {
        self.slot.clone()
    }

    fn find(&self) -> Option<(Shared, Key)> {
        let found = self.slot.get().and_then(|id| {
            let t = tree::lookup(id.tree)?;
            let live = t.try_borrow().is_ok_and(|t| t.nodes.contains_key(id.key));
            live.then_some((t, id.key))
        });
        if found.is_none() && cfg!(debug_assertions) {
            tracing::debug!("ignored a call on a handle to a missing widget");
        }
        found
    }

    fn edit(&self, bits: u8, f: impl FnOnce(&mut tree::Node)) {
        if let Some((t, k)) = self.find() {
            let mut t = t.borrow_mut();
            f(&mut t.nodes[k]);
            t.mark(k, bits);
        }
    }

    fn read<R>(&self, f: impl FnOnce(&Tree, Key) -> R) -> Option<R> {
        let (t, k) = self.find()?;
        let t = t.borrow();
        Some(f(&t, k))
    }

    /// Returns `true` while the widget is in the tree.
    pub fn is_mounted(&self) -> bool {
        self.slot.get().is_some_and(|id| {
            tree::lookup(id.tree)
                .is_some_and(|t| t.try_borrow().is_ok_and(|t| t.nodes.contains_key(id.key)))
        })
    }

    /// Returns the widget's identifier once it has been mounted.
    pub fn id(&self) -> Option<WidgetId> {
        self.slot.get()
    }

    /// Returns the widget's bounds in the window as of the last layout.
    pub fn bounds(&self) -> Option<Rect> {
        self.read(|t, k| t.nodes[k].rect)
    }

    /// Reads from the underlying widget.
    pub fn with<R>(&self, f: impl FnOnce(&W) -> R) -> Option<R> {
        let (t, k) = self.find()?;
        tree::with_widget::<W, R>(&t, k, 0, |w| f(w))
    }

    /// Changes the underlying widget and invalidates it.
    pub fn update<R>(&self, invalidate: Invalidate, f: impl FnOnce(&mut W) -> R) -> Option<R> {
        let (t, k) = self.find()?;
        tree::with_widget::<W, R>(&t, k, invalidate.bits(), f)
    }

    /// Enables or disables the widget.
    pub fn set_enabled(&self, enabled: bool) {
        if let Some((t, k)) = self.find() {
            t.borrow_mut().set_enabled(k, enabled);
        }
    }

    /// Hides or shows the widget.
    pub fn set_hidden(&self, hidden: bool) {
        self.edit(LAYOUT | PAINT, |n| n.layout.hidden = hidden);
    }

    /// Sets the width.
    pub fn set_width(&self, width: Length) {
        self.edit(LAYOUT, |n| n.layout.width = width);
    }

    /// Sets the height.
    pub fn set_height(&self, height: Length) {
        self.edit(LAYOUT, |n| n.layout.height = height);
    }

    /// Sets the background.
    pub fn set_background(&self, fill: impl Into<Brush>) {
        let fill = fill.into();
        self.edit(STYLE, |n| n.style.background = Some(fill));
    }

    /// Sets the text color.
    pub fn set_color(&self, color: Color) {
        self.edit(STYLE, |n| n.style.text_color = Some(color));
    }

    /// Sets the opacity.
    pub fn set_opacity(&self, opacity: f32) {
        if let Some((t, k)) = self.find() {
            let id = t.borrow().wid(k);
            crate::animation::set_opacity(&t, id, opacity);
        }
    }

    /// Shifts the widget visually without affecting layout.
    pub fn set_offset(&self, offset: Point) {
        if let Some((t, k)) = self.find() {
            let id = t.borrow().wid(k);
            crate::animation::set_offset(&t, id, offset);
        }
    }

    /// Moves keyboard focus to the widget before the next frame.
    pub fn focus(&self) {
        if let Some((t, k)) = self.find() {
            let mut t = t.borrow_mut();
            t.pending_focus.push((Some(k), true));
            t.needs_frame = true;
        }
    }

    /// Returns `true` if the widget has keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.read(|t, k| t.focused == Some(k)).unwrap_or(false)
    }

    /// Adds a child after the existing ones.
    pub fn push_child(&self, child: impl IntoElement) {
        if let Some((t, k)) = self.find() {
            let id = t.borrow().wid(k);
            tree::mount(&t, id, child.into_element());
        }
    }

    /// Removes every child.
    pub fn clear_children(&self) {
        if let Some((t, k)) = self.find() {
            let children = t
                .borrow()
                .nodes
                .get(k)
                .map(|n| n.children.clone())
                .unwrap_or_default();
            for child in children {
                crate::animation::remove_or_exit(&t, child);
            }
        }
    }

    /// Removes the widget and its descendants.
    pub fn remove(&self) {
        if let Some((t, k)) = self.find() {
            crate::animation::remove_or_exit(&t, k);
        }
    }
}
