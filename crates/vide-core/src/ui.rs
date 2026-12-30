//! The host-facing interface to one window's widget tree.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use vide_scene::{Color, DisplayList, Rect, Size};
use vide_text::TextSystem;

use crate::cx::Cx;
use crate::dispatch;
use crate::element::IntoElement;
use crate::event::{InputEvent, ShortcutConvention};
use crate::reactive;
use crate::style::{Cursor, WidgetState, palette};
use crate::tasks;
use crate::tree::{self, FrameStats, Key, Shared, Tree, WidgetId};
use crate::widget::Accessibility;

/// Settings for a [`Ui`].
#[derive(Clone)]
pub struct UiConfig {
    /// Size in logical pixels.
    pub size: Size,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// Color behind all widgets.
    pub background: Color,
    /// Shared text services. `None` creates one with only the bundled font.
    pub text: Option<Rc<RefCell<TextSystem>>>,
    /// Which modifier primary shortcuts use.
    pub shortcuts: ShortcutConvention,
    /// Called from any thread when background work finishes.
    pub waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Initial time on the clock used by [`Ui::advance`].
    pub now: Duration,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            size: Size::new(800.0, 600.0),
            scale: 1.0,
            background: palette::BACKGROUND,
            text: None,
            shortcuts: ShortcutConvention::default(),
            waker: None,
            now: Duration::ZERO,
        }
    }
}

impl fmt::Debug for UiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UiConfig")
            .field("size", &self.size)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

/// A snapshot of one widget, for inspection and tests.
#[derive(Clone, Debug, PartialEq)]
pub struct WidgetInfo {
    /// Identifier.
    pub id: WidgetId,
    /// Semantic description.
    pub accessibility: Accessibility,
    /// Identifier given with [`Element::id`](crate::Element::id).
    pub test_id: Option<String>,
    /// Bounds in window coordinates.
    pub bounds: Rect,
    /// Interaction state.
    pub state: WidgetState,
    /// Whether the widget can take focus.
    pub focusable: bool,
    /// Nesting depth, starting at 0 for top-level widgets.
    pub depth: usize,
}

/// The widget tree of one window, independent of any window system.
///
/// Applications normally go through `vide::App`. Hosts and test harnesses
/// drive a `Ui` directly.
///
/// ```
/// use vide_core::{Ui, UiConfig, column};
///
/// let mut ui = Ui::new(UiConfig::default(), |_| column().child(column().height(40)));
/// ui.frame();
/// assert_eq!(ui.widgets()[1].bounds.height, 40.0);
/// assert!(!ui.needs_frame());
/// ```
pub struct Ui {
    tree: Shared,
    list: DisplayList,
}

impl fmt::Debug for Ui {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ui").finish_non_exhaustive()
    }
}

fn valid_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale.clamp(0.25, 16.0)
    } else {
        1.0
    }
}

fn valid_size(size: Size) -> Size {
    Size::new(
        crate::style::nonneg(size.width),
        crate::style::nonneg(size.height),
    )
}

impl Ui {
    /// Builds a widget tree. `build` runs once.
    pub fn new<E: IntoElement>(config: UiConfig, build: impl FnOnce(&mut Cx) -> E) -> Self {
        let text = config
            .text
            .unwrap_or_else(|| Rc::new(RefCell::new(TextSystem::without_system_fonts())));
        let tree = Tree::create(
            text,
            valid_size(config.size),
            valid_scale(config.scale),
            config.background,
        );
        let (root, scope) = {
            let mut t = tree.borrow_mut();
            t.convention = config.shortcuts;
            t.tasks.waker = config.waker;
            t.now = config.now;
            let root = t.root;
            (t.wid(root), t.nodes[root].scope.0)
        };
        let _hold = reactive::hold();
        let element = Cx::build(scope, build);
        tree::mount(&tree, root, element);
        let ui = Self {
            tree,
            list: DisplayList::new(config.background),
        };
        ui.settle();
        ui
    }

    fn settle(&self) {
        let _hold = reactive::hold();
        reactive::flush();
        dispatch::settle_focus(&self.tree);
        reactive::flush();
        let mut t = self.tree.borrow_mut();
        if t.needs_frame {
            t.update();
        }
    }

    /// Applies pending state changes and recomputes layout without painting.
    pub fn update(&mut self) {
        self.settle();
    }

    /// Returns `true` if something changed since the last frame.
    pub fn needs_frame(&self) -> bool {
        if reactive::has_pending() {
            self.settle();
        }
        self.tree.borrow().needs_frame
    }

    /// Brings the tree up to date and returns what to draw.
    pub fn frame(&mut self) -> &DisplayList {
        let _hold = reactive::hold();
        reactive::flush();
        dispatch::settle_focus(&self.tree);
        reactive::flush();
        if !self.tree.borrow().needs_frame {
            return &self.list;
        }
        self.tree.borrow_mut().update();
        // Content may have moved under a still pointer.
        dispatch::update_hover(&self.tree);
        reactive::flush();
        let mut t = self.tree.borrow_mut();
        t.update();
        t.paint(&mut self.list);
        &self.list
    }

    /// Delivers one input event.
    pub fn dispatch(&mut self, event: InputEvent) {
        let _hold = reactive::hold();
        self.settle();
        dispatch::dispatch(&self.tree, event);
        self.settle();
    }

    /// Changes the size and scale of the surface.
    pub fn resize(&mut self, size: Size, scale: f32) {
        let (size, scale) = (valid_size(size), valid_scale(scale));
        let mut t = self.tree.borrow_mut();
        if t.scale != scale {
            t.scale = scale;
            t.invalidate_all();
        }
        if t.size != size {
            t.size = size;
            let root = t.root;
            t.invalidate_layout(root);
        }
    }

    /// Advances the clock used by timers and delivers finished background work.
    pub fn advance(&mut self, now: Duration) {
        {
            let mut t = self.tree.borrow_mut();
            t.now = t.now.max(now);
        }
        tasks::run(&self.tree);
        reactive::flush();
    }

    /// Returns when the next timer is due, on the clock given to
    /// [`advance`](Self::advance).
    pub fn next_timer(&self) -> Option<Duration> {
        self.tree.borrow().tasks.next_due()
    }

    /// Returns the number of background tasks still running.
    pub fn pending_tasks(&self) -> usize {
        self.tree.borrow().tasks.pending()
    }

    /// Returns the pointer shape to show.
    pub fn cursor(&self) -> Cursor {
        self.tree.borrow().cursor()
    }

    /// Returns counters for the last frame.
    pub fn stats(&self) -> FrameStats {
        self.tree.borrow().stats
    }

    /// Returns the size in logical pixels.
    pub fn size(&self) -> Size {
        self.tree.borrow().size
    }

    /// Returns the scale factor.
    pub fn scale(&self) -> f32 {
        self.tree.borrow().scale
    }

    /// Returns the focused widget, if any.
    pub fn focused(&self) -> Option<WidgetInfo> {
        let t = self.tree.borrow();
        t.focused.map(|k| info(&t, k))
    }

    /// Returns every visible widget in tree order.
    pub fn widgets(&self) -> Vec<WidgetInfo> {
        let t = self.tree.borrow();
        t.walk().into_iter().map(|k| info(&t, k)).collect()
    }

    /// Returns one widget, if it still exists.
    pub fn widget(&self, id: WidgetId) -> Option<WidgetInfo> {
        let t = self.tree.borrow();
        (id.tree == t.id && t.nodes.contains_key(id.key)).then(|| info(&t, id.key))
    }
}

fn info(t: &Tree, key: Key) -> WidgetInfo {
    let n = &t.nodes[key];
    WidgetInfo {
        id: t.wid(key),
        accessibility: t.accessibility(key),
        test_id: n.test_id.clone(),
        bounds: n.rect,
        state: n.state,
        focusable: n.focusable,
        depth: t
            .path(key)
            .iter()
            .filter(|&&k| k != t.root && k != key && !t.nodes[k].fragment)
            .count(),
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        tree::destroy(self.tree.clone());
    }
}
