//! The host-facing interface to one window's widget tree.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use vide_scene::{Color, DisplayList, Rect, Size};
use vide_text::TextSystem;

use crate::clipboard::{Clipboard, SharedClipboard};
use crate::cx::Cx;
use crate::dispatch;
use crate::element::IntoElement;
use crate::event::{InputEvent, ShortcutConvention};
use crate::reactive;
use crate::style::{Cursor, WidgetState};
use crate::tasks;
use crate::theme::{ColorScheme, Theme, ThemePreference};
use crate::tree::{self, FrameStats, Key, Shared, Tree, WidgetId};
use crate::widget::{Accessibility, Role};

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
    /// Theme preference. Tests default to dark so screenshots stay stable.
    pub theme: ThemePreference,
    /// Operating-system color scheme, when known.
    pub system_scheme: Option<ColorScheme>,
    /// Clipboard. `None` uses an in-memory clipboard.
    pub clipboard: Option<SharedClipboard>,
    /// When `true`, animations jump to their end values.
    pub reduced_motion: bool,
    /// Decoration mode reported to title bars.
    pub decorations: crate::Decorations,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            size: Size::new(800.0, 600.0),
            scale: 1.0,
            background: Theme::dark().colors.background,
            text: None,
            shortcuts: ShortcutConvention::default(),
            waker: None,
            now: Duration::ZERO,
            theme: ThemePreference::Dark,
            system_scheme: None,
            clipboard: None,
            reduced_motion: false,
            decorations: crate::Decorations::Native,
        }
    }
}

impl UiConfig {
    /// Sets the clipboard used by text editing.
    pub fn clipboard(mut self, clipboard: impl Clipboard + 'static) -> Self {
        self.clipboard = Some(Rc::new(clipboard));
        self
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
    pub fn new<E: IntoElement>(config: UiConfig, build: impl FnOnce(Cx) -> E) -> Self {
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
            t.theme_preference = config.theme;
            t.system_scheme = config.system_scheme;
            t.theme = Theme::resolve(config.theme, config.system_scheme);
            t.background = if config.background == Theme::dark().colors.background {
                t.theme.colors.background
            } else {
                config.background
            };
            if let Some(clipboard) = config.clipboard.clone() {
                t.clipboard = clipboard;
            }
            t.reduced_motion = config.reduced_motion;
            t.chrome.decorations = config.decorations;
            let root = t.root;
            (t.wid(root), t.nodes[root].scope.0)
        };
        {
            let (size_signal, theme_signal, chrome_signal) = reactive::in_scope(scope, || {
                (
                    crate::Signal::new(valid_size(config.size)),
                    crate::Signal::new(tree.borrow().theme),
                    crate::Signal::new(tree.borrow().chrome),
                )
            });
            let mut t = tree.borrow_mut();
            t.size_signal = Some(size_signal);
            t.theme_signal = Some(theme_signal);
            t.chrome_signal = Some(chrome_signal);
        }
        crate::overlay::mount_overlay(&tree);
        let _hold = reactive::hold();
        let element = Cx::build(scope, build);
        tree::mount(&tree, root, element);
        crate::overlay::mount_overlay(&tree);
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
        let t = self.tree.borrow();
        t.needs_frame || t.animations.active()
    }

    /// Brings the tree up to date and returns what to draw.
    pub fn frame(&mut self) -> &DisplayList {
        let _hold = reactive::hold();
        reactive::flush();
        dispatch::settle_focus(&self.tree);
        reactive::flush();
        crate::animation::tick(&self.tree);
        reactive::flush();
        if !self.needs_frame() {
            return &self.list;
        }
        self.tree.borrow_mut().update();
        // Content may have moved under a still pointer.
        dispatch::update_hover(&self.tree);
        reactive::flush();
        let mut t = self.tree.borrow_mut();
        t.update();
        t.paint(&mut self.list);
        t.refresh_chrome_hits();
        &self.list
    }

    /// Updates focus, maximized and fullscreen state for title bars.
    pub fn set_chrome(&mut self, chrome: crate::chrome::WindowChrome) {
        let signal = {
            let mut t = self.tree.borrow_mut();
            if t.chrome == chrome {
                return;
            }
            t.chrome = chrome;
            t.needs_frame = true;
            t.invalidate_all();
            t.chrome_signal
        };
        if let Some(signal) = signal {
            signal.set(chrome);
        }
    }

    /// Returns the current chrome state.
    pub fn chrome(&self) -> crate::chrome::WindowChrome {
        self.tree.borrow().chrome
    }

    /// Takes the next window command requested by a title bar or drag region.
    pub fn take_window_command(&mut self) -> Option<crate::chrome::WindowCommand> {
        self.tree.borrow_mut().window_command.take()
    }

    /// Whether a press at `point` should move the window.
    pub fn wants_drag(&self, point: vide_scene::Point) -> bool {
        self.tree.borrow().wants_drag(point)
    }

    /// Maximize button bounds in logical pixels, when a title bar drew one.
    pub fn maximize_button(&self) -> Option<vide_scene::Rect> {
        self.tree.borrow().maximize_button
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
            if let Some(signal) = t.size_signal {
                drop(t);
                signal.set(size);
                t = self.tree.borrow_mut();
            }
            let root = t.root;
            t.invalidate_layout(root);
        }
    }

    /// Updates the system color scheme and reapplies the theme preference.
    pub fn set_system_scheme(&mut self, scheme: Option<ColorScheme>) {
        self.tree.borrow_mut().system_scheme = scheme;
        if self.tree.borrow().theme_locked {
            return;
        }
        let preference = self.tree.borrow().theme_preference;
        apply_theme_preference(&self.tree, preference);
    }

    /// Chooses light, dark, or the operating-system theme and reapplies it.
    pub fn set_theme_preference(&mut self, preference: ThemePreference) {
        apply_theme_preference(&self.tree, preference);
    }

    /// Replaces the active theme.
    pub fn set_theme(&mut self, theme: Theme) {
        apply_theme(&self.tree, theme);
    }

    /// Returns the active theme.
    pub fn theme(&self) -> Theme {
        self.tree.borrow().theme
    }

    /// Whether the focused widget wants IME, and the caret area if known.
    pub fn ime(&self) -> Option<Rect> {
        let t = self.tree.borrow();
        let key = t.focused?;
        let node = t.nodes.get(key)?;
        let widget = node.widget.as_ref()?;
        if !widget.wants_ime() {
            return None;
        }
        Some(widget.ime_area().unwrap_or(node.rect))
    }

    /// Builds a backend-neutral accessibility tree for screen readers.
    pub fn accessibility_tree(&self) -> AccessTree {
        let t = self.tree.borrow();
        AccessTree {
            root: access_node(&t, t.root),
            focus: t.focused.map(access_id),
        }
    }

    /// Performs an accessibility action requested by a screen reader.
    pub fn accessibility_action(&mut self, id: u64, action: AccessAction) {
        let key = {
            let t = self.tree.borrow();
            t.nodes
                .iter()
                .find(|(k, _)| access_id(*k) == id)
                .map(|(k, _)| k)
        };
        let Some(key) = key else { return };
        match action {
            AccessAction::Focus => dispatch::set_focus(&self.tree, Some(key), true),
            AccessAction::Click => {
                let center = self.tree.borrow().nodes[key].rect.center();
                self.dispatch(crate::InputEvent::PointerMoved(center));
                self.dispatch(crate::InputEvent::PointerDown(
                    crate::PointerButton::Primary,
                ));
                self.dispatch(crate::InputEvent::PointerUp(crate::PointerButton::Primary));
            }
        }
        self.settle();
    }

    /// Advances the clock used by timers and delivers finished background work.
    pub fn advance(&mut self, now: Duration) {
        {
            let mut t = self.tree.borrow_mut();
            t.now = t.now.max(now);
        }
        tasks::run(&self.tree);
        crate::animation::tick(&self.tree);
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

/// One node in the accessibility tree exposed to the host.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessNode {
    /// Stable identifier for this run of the tree.
    pub id: u64,
    /// Semantic description.
    pub info: Accessibility,
    /// Bounds in window coordinates.
    pub bounds: Rect,
    /// Whether the widget can take focus.
    pub focusable: bool,
    /// Child nodes, in tree order.
    pub children: Vec<AccessNode>,
}

/// Accessibility snapshot of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessTree {
    /// Root node, covering the window.
    pub root: AccessNode,
    /// Focused node id, if any.
    pub focus: Option<u64>,
}

/// An action a screen reader can request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessAction {
    /// Move keyboard focus to the node.
    Focus,
    /// Activate the node.
    Click,
}

fn access_id(key: Key) -> u64 {
    use slotmap::Key as _;
    key.data().as_ffi()
}

fn access_node(t: &Tree, key: Key) -> AccessNode {
    let node = &t.nodes[key];
    let mut children = Vec::new();
    for &c in &node.children {
        if t.nodes[c].layout.hidden || t.nodes[c].exiting {
            continue;
        }
        if t.nodes[c].fragment {
            collect_fragment(t, c, &mut children);
        } else {
            children.push(access_node(t, c));
        }
    }
    let mut info = if key == t.root {
        Accessibility {
            role: Role::Group,
            label: "Window".into(),
            ..Accessibility::default()
        }
    } else {
        t.accessibility(key)
    };
    if info.role == Role::Generic && children.iter().any(|c| c.info.role != Role::Generic) {
        info.role = Role::Group;
    }
    AccessNode {
        id: access_id(key),
        info,
        bounds: if key == t.root {
            Rect::new(0.0, 0.0, t.size.width, t.size.height)
        } else {
            node.rect
        },
        focusable: node.focusable,
        children,
    }
}

fn collect_fragment(t: &Tree, key: Key, out: &mut Vec<AccessNode>) {
    for &c in &t.nodes[key].children {
        if t.nodes[c].layout.hidden || t.nodes[c].exiting {
            continue;
        }
        if t.nodes[c].fragment {
            collect_fragment(t, c, out);
        } else {
            out.push(access_node(t, c));
        }
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        tree::destroy(self.tree.clone());
    }
}

pub(crate) fn apply_theme_preference(tree: &Shared, preference: ThemePreference) {
    let theme = {
        let mut t = tree.borrow_mut();
        t.theme_preference = preference;
        t.theme_locked = false;
        Theme::resolve(preference, t.system_scheme)
    };
    apply_theme(tree, theme);
}

pub(crate) fn apply_theme(tree: &Shared, theme: Theme) {
    let mut t = tree.borrow_mut();
    if t.theme == theme {
        return;
    }
    t.theme = theme;
    t.background = theme.colors.background;
    if let Some(signal) = t.theme_signal {
        drop(t);
        signal.set(theme);
        t = tree.borrow_mut();
    }
    t.invalidate_all();
}
