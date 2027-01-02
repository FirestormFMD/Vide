//! The retained widget tree.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use slotmap::{SlotMap, new_key_type};
use vide_scene::{Brush, Color, DrawCommand, Point, Quad, Rect, Size};

use crate::animation::{self, Animations, PendingShow, Transition};
use crate::clipboard::{MemoryClipboard, SharedClipboard};
use crate::cx::Cx;
use crate::element::{AnyElement, Content, Desc, Handler, downcast};
use crate::event::{Modifiers, Phase, PointerButton, Shortcut, ShortcutConvention};
use crate::reactive::{self, OwnedScope, ScopeKey};
use crate::style::{Cursor, Flow, LayoutStyle, Length, Style, StyleOverrides, WidgetState};
use crate::tasks::Tasks;
use crate::theme::{ColorScheme, Theme, ThemePreference};
use crate::widget::{Accessibility, LayoutCx, PaintCx, Role, SharedText, Widget};

new_key_type! {
    pub(crate) struct Key;
}

pub(crate) const STYLE: u8 = 1;
pub(crate) const LAYOUT: u8 = 2;
pub(crate) const COMPOSE: u8 = 4;
pub(crate) const PAINT: u8 = 8;

/// Identifies one widget in one window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WidgetId {
    pub(crate) tree: u64,
    pub(crate) key: Key,
}

pub(crate) type Shared = Rc<RefCell<Tree>>;

thread_local! {
    static TREES: RefCell<HashMap<u64, Weak<RefCell<Tree>>>> = RefCell::new(HashMap::new());
}

pub(crate) fn lookup(id: u64) -> Option<Shared> {
    TREES
        .try_with(|t| t.borrow().get(&id).and_then(Weak::upgrade))
        .ok()
        .flatten()
}

pub(crate) type ShortcutList = Vec<(Shortcut, Box<dyn FnMut()>)>;

pub(crate) struct Node {
    pub parent: Option<Key>,
    pub children: Vec<Key>,
    /// Children with fragments flattened away.
    pub layout_children: Vec<Key>,
    pub fragment: bool,
    /// `None` for fragments and while the widget is running a hook.
    pub widget: Option<Box<dyn Widget>>,
    pub scope: OwnedScope,
    pub layout: LayoutStyle,
    pub taffy: taffy::Style,
    pub cache: taffy::Cache,
    pub computed: taffy::Layout,
    pub style: StyleOverrides,
    pub resolved: Style,
    pub state: WidgetState,
    pub enabled: bool,
    pub dirty: u8,
    /// Window-space bounds after composition.
    pub rect: Rect,
    pub opacity: f32,
    pub painted: Vec<DrawCommand>,
    pub painted_at: Rect,
    pub handlers: Vec<(Phase, Handler)>,
    pub shortcuts: ShortcutList,
    pub clickable: bool,
    pub focusable: bool,
    pub cursor: Option<Cursor>,
    pub role: Option<Role>,
    pub label: Option<String>,
    pub test_id: Option<String>,
    /// Scroll offset in logical pixels.
    pub scroll: Point,
    /// Size of laid-out children, used to clamp scrolling.
    pub content_size: Size,
    /// Hits pass through unless a child is hit.
    pub passthrough: bool,
    /// This overlay traps focus while it is mounted.
    pub modal: bool,
    /// Default transition for opacity, offset and style changes.
    pub transition: Option<Transition>,
    /// Fade and stay mounted until this finishes after insertion.
    pub enter: Option<Transition>,
    /// Fade out before removal.
    pub exit: Option<Transition>,
    /// Animate to a new layout position after a relayout.
    pub layout_animation: Option<Transition>,
    /// Target opacity written by bindings.
    pub opacity_target: f32,
    /// Target offset written by bindings.
    pub offset_target: Point,
    /// Visual shift while a layout animation runs.
    pub layout_shift: Point,
    /// Last layout position in the parent, used by layout animation.
    pub layout_pos: Option<Point>,
    /// Style the widget is moving toward.
    pub style_target: Option<Style>,
    /// Whether the first style resolve has happened.
    pub style_ready: bool,
    /// Whether the enter animation has started.
    pub entered: bool,
    /// Whether this widget is fading out before removal.
    pub exiting: bool,
    /// Dragging this widget moves the window.
    pub drag_region: bool,
    /// Activating this widget runs a window control.
    pub window_control: Option<crate::chrome::WindowControl>,
}

impl Node {
    fn new(scope: OwnedScope, parent: Option<Key>) -> Self {
        Self {
            parent,
            children: Vec::new(),
            layout_children: Vec::new(),
            fragment: false,
            widget: None,
            scope,
            layout: LayoutStyle::default(),
            taffy: taffy::Style::DEFAULT,
            cache: taffy::Cache::new(),
            computed: taffy::Layout::new(),
            style: StyleOverrides::default(),
            resolved: Style::default(),
            state: WidgetState::default(),
            enabled: true,
            dirty: STYLE | LAYOUT | COMPOSE | PAINT,
            rect: Rect::default(),
            opacity: 1.0,
            painted: Vec::new(),
            painted_at: Rect::default(),
            handlers: Vec::new(),
            shortcuts: Vec::new(),
            clickable: false,
            focusable: false,
            cursor: None,
            role: None,
            label: None,
            test_id: None,
            scroll: Point::ZERO,
            content_size: Size::default(),
            passthrough: false,
            modal: false,
            transition: None,
            enter: None,
            exit: None,
            layout_animation: None,
            opacity_target: 1.0,
            offset_target: Point::ZERO,
            layout_shift: Point::ZERO,
            layout_pos: None,
            style_target: None,
            style_ready: false,
            entered: true,
            exiting: false,
            drag_region: false,
            window_control: None,
        }
    }
}

/// Counters describing the work done for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    /// Total frames produced so far.
    pub frames: u64,
    /// Widgets whose style was resolved in the last frame.
    pub styled: usize,
    /// Widgets whose layout was recomputed in the last frame.
    pub laid_out: usize,
    /// Widgets repainted in the last frame.
    pub painted: usize,
}

pub(crate) type Waker = Arc<dyn Fn() + Send + Sync>;

pub(crate) struct Tree {
    pub id: u64,
    pub nodes: SlotMap<Key, Node>,
    pub root: Key,
    pub text: SharedText,
    pub size: Size,
    pub scale: f32,
    pub background: Color,
    pub needs_frame: bool,
    pub needs_layout: bool,
    pub stats: FrameStats,
    work: FrameStats,
    pub atlas_generation: u64,
    pub pointer: Option<Point>,
    pub hovered: Vec<Key>,
    pub pressed: Option<(Key, PointerButton)>,
    pub captured: Option<Key>,
    pub focused: Option<Key>,
    pub focus_visible: bool,
    pub modifiers: Modifiers,
    pub convention: ShortcutConvention,
    pub pending_focus: Vec<(Option<Key>, bool)>,
    pub tasks: Tasks,
    pub now: Duration,
    pub theme: Theme,
    pub theme_preference: ThemePreference,
    /// When `true`, [`crate::Cx::set_theme`] pinned a theme until the preference changes.
    pub theme_locked: bool,
    pub system_scheme: Option<ColorScheme>,
    pub size_signal: Option<crate::Signal<Size>>,
    pub theme_signal: Option<crate::Signal<Theme>>,
    pub overlay: Option<Key>,
    pub modal: Option<Key>,
    pub clipboard: SharedClipboard,
    pub animations: Animations,
    pub reduced_motion: bool,
    pub pending_shows: Vec<PendingShow>,
    pub chrome: crate::chrome::WindowChrome,
    pub chrome_signal: Option<crate::Signal<crate::chrome::WindowChrome>>,
    pub window_command: Option<crate::chrome::WindowCommand>,
    pub maximize_button: Option<Rect>,
}

impl Tree {
    pub fn create(text: SharedText, size: Size, scale: f32, background: Color) -> Shared {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut nodes = SlotMap::with_key();
        let mut root = Node::new(OwnedScope::root(id), None);
        root.layout.flow = Flow::Column;
        root.widget = Some(Box::new(crate::widget::Container));
        let root = nodes.insert(root);
        let tree = Rc::new(RefCell::new(Self {
            id,
            nodes,
            root,
            text,
            size,
            scale,
            background,
            needs_frame: true,
            needs_layout: true,
            stats: FrameStats::default(),
            work: FrameStats::default(),
            atlas_generation: 0,
            pointer: None,
            hovered: Vec::new(),
            pressed: None,
            captured: None,
            focused: None,
            focus_visible: false,
            modifiers: Modifiers::NONE,
            convention: ShortcutConvention::default(),
            pending_focus: Vec::new(),
            tasks: Tasks::default(),
            now: Duration::ZERO,
            theme: Theme::dark(),
            theme_preference: ThemePreference::Dark,
            theme_locked: false,
            system_scheme: None,
            size_signal: None,
            theme_signal: None,
            overlay: None,
            modal: None,
            clipboard: Rc::new(MemoryClipboard::new()),
            animations: Animations::default(),
            reduced_motion: false,
            pending_shows: Vec::new(),
            chrome: crate::chrome::WindowChrome::default(),
            chrome_signal: None,
            window_command: None,
            maximize_button: None,
        }));
        TREES.with(|t| t.borrow_mut().insert(id, Rc::downgrade(&tree)));
        tree
    }

    pub fn wid(&self, key: Key) -> WidgetId {
        WidgetId { tree: self.id, key }
    }

    pub fn mark(&mut self, key: Key, bits: u8) {
        let Some(node) = self.nodes.get_mut(key) else {
            return;
        };
        node.dirty |= bits;
        self.needs_frame = true;
        if bits & LAYOUT != 0 {
            self.invalidate_layout(key);
        }
    }

    pub fn invalidate_layout(&mut self, key: Key) {
        self.needs_layout = true;
        self.needs_frame = true;
        let mut at = Some(key);
        while let Some(k) = at {
            let Some(node) = self.nodes.get_mut(k) else {
                break;
            };
            node.cache.clear();
            node.dirty |= LAYOUT;
            at = node.parent;
        }
    }

    pub fn invalidate_all(&mut self) {
        for node in self.nodes.values_mut() {
            node.cache.clear();
            node.dirty = STYLE | LAYOUT | COMPOSE | PAINT;
        }
        self.needs_layout = true;
        self.needs_frame = true;
    }

    pub fn set_enabled(&mut self, key: Key, enabled: bool) {
        if let Some(node) = self.nodes.get_mut(key)
            && node.enabled != enabled
        {
            node.enabled = enabled;
            self.mark(key, STYLE);
        }
    }

    pub fn reorder(&mut self, key: Key, order: Vec<Key>) {
        if let Some(node) = self.nodes.get_mut(key)
            && node.children != order
        {
            node.children = order;
            self.mark(key, LAYOUT | COMPOSE);
        }
    }

    /// The path from the root down to `key`.
    pub fn path(&self, key: Key) -> Vec<Key> {
        let mut path = Vec::new();
        let mut at = Some(key);
        while let Some(k) = at {
            let Some(node) = self.nodes.get(k) else {
                break;
            };
            path.push(k);
            at = node.parent;
        }
        path.reverse();
        path
    }

    pub fn is_visible(&self, key: Key) -> bool {
        let path = self.path(key);
        !path.is_empty() && path.iter().all(|&k| !self.nodes[k].layout.hidden)
    }

    pub fn is_enabled(&self, key: Key) -> bool {
        let path = self.path(key);
        !path.is_empty() && path.iter().all(|&k| self.nodes[k].enabled)
    }

    pub fn can_focus(&self, key: Key) -> bool {
        self.nodes
            .get(key)
            .is_some_and(|n| n.focusable && !n.exiting)
            && self.is_visible(key)
            && self.is_enabled(key)
            && self.modal.is_none_or(|m| self.path(key).contains(&m))
    }

    /// Visible widgets in tree order, which is also the Tab order.
    pub fn walk(&self) -> Vec<Key> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(k) = stack.pop() {
            let node = &self.nodes[k];
            if node.layout.hidden {
                continue;
            }
            if k != self.root && !node.fragment {
                out.push(k);
            }
            stack.extend(node.children.iter().rev());
        }
        out
    }

    pub fn accessibility(&self, key: Key) -> Accessibility {
        let node = &self.nodes[key];
        let mut info = Accessibility::default();
        if let Some(w) = &node.widget {
            w.accessibility(&mut info);
        }
        if node.clickable && info.role == Role::Generic {
            info.role = Role::Button;
        }
        if let Some(role) = node.role {
            info.role = role;
        }
        if let Some(label) = &node.label {
            info.label = label.clone();
        } else if info.label.is_empty()
            && matches!(
                info.role,
                Role::Button | Role::CheckBox | Role::Switch | Role::Radio | Role::Tab
            )
        {
            // Name composite controls after the text inside them.
            let mut parts = Vec::new();
            self.collect_labels(key, &mut parts);
            info.label = parts.join(" ");
        }
        info.disabled = node.state.disabled;
        if node.state.selected {
            info.selected = Some(true);
        }
        info
    }

    fn collect_labels(&self, key: Key, out: &mut Vec<String>) {
        for &c in &self.nodes[key].children {
            let node = &self.nodes[c];
            if node.layout.hidden {
                continue;
            }
            let mut info = Accessibility::default();
            if let Some(w) = &node.widget {
                w.accessibility(&mut info);
            }
            let label = node.label.clone().unwrap_or(info.label);
            if label.is_empty() {
                self.collect_labels(c, out);
            } else {
                out.push(label);
            }
        }
    }

    /// Whether a press at `point` should start a window drag.
    ///
    /// Interactive children, including window buttons, win over the drag region.
    pub fn wants_drag(&self, point: Point) -> bool {
        let Some(hit) = self.hit(point) else {
            return false;
        };
        let mut key = Some(hit);
        while let Some(k) = key {
            let Some(node) = self.nodes.get(k) else {
                return false;
            };
            if node.window_control.is_some() || node.clickable || node.focusable {
                return false;
            }
            if node.drag_region {
                return true;
            }
            key = node.parent;
        }
        false
    }

    /// Records the maximize button bounds for platform hit testing.
    pub fn refresh_chrome_hits(&mut self) {
        self.maximize_button = self.nodes.iter().find_map(|(_, node)| {
            (node.window_control == Some(crate::chrome::WindowControl::Maximize)
                && !node.exiting
                && !node.layout.hidden)
                .then_some(node.rect)
        });
    }

    /// The deepest widget under `point`.
    pub fn hit(&self, point: Point) -> Option<Key> {
        match self.shadow_frame() {
            Some(frame) if !frame.contains(point) => self.backdrop_hit(frame),
            _ => self.hit_in(self.root, point),
        }
    }

    /// The visible frame, when a shadow margin surrounds it.
    pub fn shadow_frame(&self) -> Option<Rect> {
        (self.chrome.shadow_insets() != crate::Insets::default())
            .then(|| self.chrome.frame(self.size))
    }

    /// A press in the shadow margin reaches an overlay that covers the whole
    /// frame, so it still dismisses menus and dialogs.
    fn backdrop_hit(&self, frame: Rect) -> Option<Key> {
        let mut children = Vec::new();
        crate::layout::flatten(&self.nodes, self.overlay?, &mut children);
        children.into_iter().rev().find(|&c| {
            let node = &self.nodes[c];
            !node.passthrough && !node.exiting && !node.layout.hidden && node.rect == frame
        })
    }

    fn hit_in(&self, key: Key, point: Point) -> Option<Key> {
        let node = &self.nodes[key];
        if node.layout.hidden || node.exiting {
            return None;
        }
        let inside = node.rect.contains(point);
        if (node.style.clip || node.layout.scroll) && !inside {
            return None;
        }
        for &c in node.children.iter().rev() {
            if let Some(hit) = self.hit_in(c, point) {
                return Some(hit);
            }
        }
        if node.passthrough {
            return None;
        }
        (inside && !node.fragment).then_some(key)
    }

    pub fn cursor(&self) -> Cursor {
        let target = self.captured.or(self.hovered.last().copied());
        let Some(target) = target else {
            return Cursor::Default;
        };
        if !self.is_enabled(target) {
            return Cursor::Default;
        }
        self.path(target)
            .into_iter()
            .rev()
            .find_map(|k| {
                let n = &self.nodes[k];
                n.cursor
                    .or_else(|| n.widget.as_ref().and_then(|w| w.cursor()))
                    .or(n.clickable.then_some(Cursor::Pointer))
            })
            .unwrap_or_default()
    }

    // ---- frame pipeline ----

    pub fn update(&mut self) {
        let root = self.root;
        let inherited = Style {
            text_color: self.theme.colors.text,
            theme: self.theme,
            ..Style::default()
        };
        self.resolve_style(root, &inherited, false, false);
        if self.needs_layout {
            self.compute_layout();
            self.needs_layout = false;
        }
        self.finish_layout(root);
        animation::layout_moved(self, root, false);
        self.compose(root, Point::ZERO, 1.0);
    }

    fn finish_layout(&mut self, key: Key) {
        let children = self.nodes[key].children.clone();
        for c in children {
            self.finish_layout(c);
        }
        let node = &self.nodes[key];
        if node.fragment || node.layout.hidden {
            return;
        }
        let rect = {
            // Bounds are not composed yet; use computed size at origin.
            let l = node.computed;
            Rect::new(0.0, 0.0, l.size.width, l.size.height)
        };
        let p = node.computed.padding;
        let content = Rect::new(
            p.left,
            p.top,
            (rect.width - p.left - p.right).max(0.0),
            (rect.height - p.top - p.bottom).max(0.0),
        );
        let mut content_size = Size::new(content.width, content.height);
        for &c in &self.nodes[key].layout_children {
            let child = &self.nodes[c];
            if child.layout.hidden {
                continue;
            }
            let l = &child.computed;
            content_size.width = content_size.width.max(l.location.x + l.size.width - p.left);
            content_size.height = content_size
                .height
                .max(l.location.y + l.size.height - p.top);
        }
        self.nodes[key].content_size = content_size;
        if self.nodes[key].layout.scroll {
            let max_x = (content_size.width - content.width).max(0.0);
            let max_y = (content_size.height - content.height).max(0.0);
            let scroll = &mut self.nodes[key].scroll;
            scroll.x = scroll.x.clamp(0.0, max_x);
            scroll.y = scroll.y.clamp(0.0, max_y);
        }
        let mut widget = self.nodes[key].widget.take();
        if let Some(w) = widget.as_mut() {
            let node = &mut self.nodes[key];
            w.after_layout(&mut LayoutCx {
                bounds: rect,
                content,
                content_size,
                scroll: &mut node.scroll,
            });
        }
        self.nodes[key].widget = widget;
        if self.nodes[key].layout.scroll {
            let content_w = content.width;
            let content_h = content.height;
            let size = self.nodes[key].content_size;
            let max_x = (size.width - content_w).max(0.0);
            let max_y = (size.height - content_h).max(0.0);
            let scroll = &mut self.nodes[key].scroll;
            scroll.x = scroll.x.clamp(0.0, max_x);
            scroll.y = scroll.y.clamp(0.0, max_y);
        }
    }

    fn resolve_style(&mut self, key: Key, inherited: &Style, disabled: bool, force: bool) {
        let node = &mut self.nodes[key];
        let force = force || node.dirty & STYLE != 0;
        let disabled = disabled || !node.enabled;
        let mut passed = None;
        if force {
            node.dirty &= !STYLE;
            let mut style = Style {
                text_color: inherited.text_color,
                font_size: inherited.font_size,
                font_weight: inherited.font_weight,
                font_family: inherited.font_family.clone(),
                theme: inherited.theme,
                ..Style::default()
            };
            let mut relayout = false;
            if !node.fragment {
                node.state.disabled = disabled;
                if let Some(w) = &node.widget {
                    w.style(node.state, &mut style);
                }
                node.style.apply(&mut style, node.state);
                let filled = !matches!(style.background, Brush::Solid(c) if c.to_f32()[3] <= 0.0)
                    || style.border_width > 0.0;
                if node.style.bevel.is_none() {
                    style.apply_theme_chrome(style.theme.look, filled);
                }
                if node.state.pressed && style.bevel == crate::style::Bevel::Raised {
                    style.bevel = crate::style::Bevel::Sunken;
                }
                self.work.styled += 1;
                let old = &node.resolved;
                relayout = old.font_size != style.font_size
                    || old.font_weight != style.font_weight
                    || old.font_family != style.font_family;
                if *old != style {
                    node.dirty |= PAINT;
                }
            }
            let _ = node;
            animation::apply_resolved_style(self, key, style);
            passed = Some(self.nodes[key].resolved.clone());
            if relayout {
                self.invalidate_layout(key);
            }
        } else if !node.children.is_empty() {
            passed = Some(node.resolved.clone());
        }
        if let Some(style) = passed {
            for i in 0..self.nodes[key].children.len() {
                let c = self.nodes[key].children[i];
                self.resolve_style(c, &style, disabled, force);
            }
        }
    }

    fn compose(&mut self, key: Key, origin: Point, opacity: f32) {
        let node = &mut self.nodes[key];
        if node.layout.hidden {
            return;
        }
        let (mut origin, mut opacity) = (origin, opacity);
        if !node.fragment {
            let l = &node.computed;
            let o = node.style.offset;
            let shift = node.layout_shift;
            origin = origin.offset(l.location.x + o.x + shift.x, l.location.y + o.y + shift.y);
            opacity *= node.style.opacity;
            let rect = Rect::new(origin.x, origin.y, l.size.width, l.size.height);
            if rect.size() != node.rect.size() {
                node.dirty |= PAINT;
            }
            node.rect = rect;
            node.opacity = opacity;
        }
        node.dirty &= !(COMPOSE | LAYOUT);
        let scroll = if self.nodes[key].layout.scroll {
            self.nodes[key].scroll
        } else {
            Point::ZERO
        };
        let child_origin = origin.offset(-scroll.x, -scroll.y);
        for i in 0..self.nodes[key].children.len() {
            let c = self.nodes[key].children[i];
            self.compose(c, child_origin, opacity);
        }
    }

    pub fn paint(&mut self, list: &mut vide_scene::DisplayList) {
        let text = self.text.clone();
        let mut text = text.borrow_mut();
        let generation = text.cache_generation();
        if generation != self.atlas_generation {
            for n in self.nodes.values_mut() {
                n.dirty |= PAINT;
            }
        }
        list.clear();
        list.set_background(if self.shadow_frame().is_some() {
            Color::TRANSPARENT
        } else {
            self.background
        });
        list.set_scale(self.scale);
        self.paint_node(self.root, &mut text, list);
        if text.cache_generation() != generation {
            // Some widgets still point at an old atlas page. Repaint them
            // once more so a single page stays alive.
            for n in self.nodes.values_mut() {
                n.dirty |= PAINT;
            }
            list.clear();
            self.paint_node(self.root, &mut text, list);
        }
        self.atlas_generation = text.cache_generation();
        self.work.frames = self.stats.frames + 1;
        self.stats = std::mem::take(&mut self.work);
        self.needs_frame = false;
    }

    fn paint_node(
        &mut self,
        key: Key,
        text: &mut vide_text::TextSystem,
        list: &mut vide_scene::DisplayList,
    ) {
        let scale = self.scale;
        let is_root = key == self.root;
        {
            let node = &self.nodes[key];
            if node.layout.hidden || (!node.fragment && node.opacity <= 0.0) {
                return;
            }
        }
        let layered = {
            let node = &self.nodes[key];
            !node.fragment
                && (node.style.opacity < 1.0
                    || node.resolved.blur > 0.0
                    || node.resolved.backdrop_blur > 0.0)
        };
        if layered {
            let node = &self.nodes[key];
            list.push_layer(
                vide_scene::Layer::new(node.rect)
                    .radius(node.resolved.corners)
                    .opacity(node.style.opacity)
                    .blur(node.resolved.blur)
                    .backdrop_blur(node.resolved.backdrop_blur),
            );
        }
        let fragment = self.nodes[key].fragment;
        if !fragment && !is_root {
            let node = &mut self.nodes[key];
            if node.dirty & PAINT != 0 {
                node.dirty &= !PAINT;
                let mut scratch = vide_scene::DisplayList::new(Color::TRANSPARENT);
                scratch.set_scale(scale);
                paint_widget(node, text, &mut scratch);
                node.painted = scratch.commands().to_vec();
                node.painted_at = node.rect;
                self.work.painted += 1;
            }
            let node = &self.nodes[key];
            let delta = Point::new(
                node.rect.x - node.painted_at.x,
                node.rect.y - node.painted_at.y,
            );
            // Opacity is applied by compositing layers, so cached commands
            // stay fully opaque and overlapping shapes fade as a group.
            for c in &node.painted {
                if delta == Point::ZERO {
                    list.push(c.clone());
                } else {
                    list.push(c.transformed(delta, 1.0, scale));
                }
            }
        }
        let frame = if self.overlay == Some(key) {
            self.shadow_frame().map(|frame| {
                // Follow the rounded corners of the window frame.
                let corners = self.nodes[self.root]
                    .layout_children
                    .first()
                    .and_then(|&shell| self.nodes[shell].layout_children.first())
                    .map(|&inner| &self.nodes[inner])
                    .filter(|inner| inner.rect == frame)
                    .map_or(vide_scene::Corners::ZERO, |inner| inner.resolved.corners);
                (frame, corners)
            })
        } else {
            None
        };
        let node = &self.nodes[key];
        let clip = node.style.clip || node.layout.scroll || frame.is_some();
        if let Some((rect, corners)) = frame {
            list.push_clip(rect, corners);
        } else if clip {
            list.push_clip(node.rect, node.resolved.corners);
        }
        for i in 0..self.nodes[key].children.len() {
            let c = self.nodes[key].children[i];
            self.paint_node(c, text, list);
        }
        if clip {
            list.pop_clip();
        }
        if layered {
            list.pop_layer();
        }
    }
}

fn paint_widget(
    node: &mut Node,
    text: &mut vide_text::TextSystem,
    list: &mut vide_scene::DisplayList,
) {
    let rect = node.rect;
    let style = &node.resolved;
    let mut shadows = Vec::new();
    if let Some(shadow) = style.shadow {
        shadows.push(shadow);
    }
    shadows.extend(style.effects.iter().copied());
    for mut shadow in shadows {
        if shadow.inset {
            continue;
        }
        shadow.rect = rect;
        shadow.corners = style.corners;
        list.shadow(shadow);
    }
    let filled = !matches!(style.background, Brush::Solid(c) if c.to_f32()[3] <= 0.0);
    let bordered = style.border_width > 0.0 && style.border_color.to_f32()[3] > 0.0;
    if filled || bordered {
        let mut quad = Quad::new(rect, style.background.clone()).radius(style.corners);
        if bordered {
            quad = quad.border(style.border_width, style.border_color);
        }
        list.quad(quad);
    }
    if filled {
        paint_bevel(style, rect, list);
        for mut shadow in style.effects.iter().copied() {
            if !shadow.inset {
                continue;
            }
            shadow.rect = rect;
            shadow.corners = style.corners;
            list.shadow(shadow);
        }
        if let Some(mut shadow) = style.shadow
            && shadow.inset
        {
            shadow.rect = rect;
            shadow.corners = style.corners;
            list.shadow(shadow);
        }
    }
    let p = node.computed.padding;
    let content = Rect::new(
        rect.x + p.left,
        rect.y + p.top,
        (rect.width - p.left - p.right).max(0.0),
        (rect.height - p.top - p.bottom).max(0.0),
    );
    if let Some(w) = node.widget.as_mut() {
        let mut cx = PaintCx {
            bounds: rect,
            content,
            style,
            state: node.state,
            text,
            list,
        };
        w.paint(&mut cx);
    }
    if node.layout.scroll {
        paint_scrollbars(node, list);
    }
    if node.state.focus_visible {
        let fitted = style.corners.fit(rect.size());
        list.quad(
            Quad::new(rect.inset(-3.0), Color::TRANSPARENT)
                .radius(fitted.map(|r| r + 3.0))
                .border(2.0, style.theme.colors.focus),
        );
    }
}

fn paint_bevel(style: &Style, rect: Rect, list: &mut vide_scene::DisplayList) {
    use crate::style::Bevel;
    if style.bevel == Bevel::None || rect.width < 4.0 || rect.height < 4.0 {
        return;
    }
    let (hi, lo) = match style.bevel {
        Bevel::Raised => (Color::WHITE.with_alpha(0.75), Color::BLACK.with_alpha(0.35)),
        Bevel::Sunken => (Color::BLACK.with_alpha(0.35), Color::WHITE.with_alpha(0.55)),
        Bevel::None => return,
    };
    let w = 1.0;
    list.quad(Quad::new(
        Rect::new(rect.x + 1.0, rect.y + 1.0, (rect.width - 2.0).max(0.0), w),
        hi,
    ));
    list.quad(Quad::new(
        Rect::new(rect.x + 1.0, rect.y + 1.0, w, (rect.height - 2.0).max(0.0)),
        hi,
    ));
    list.quad(Quad::new(
        Rect::new(
            rect.x + 1.0,
            rect.bottom() - 2.0,
            (rect.width - 2.0).max(0.0),
            w,
        ),
        lo,
    ));
    list.quad(Quad::new(
        Rect::new(
            rect.right() - 2.0,
            rect.y + 1.0,
            w,
            (rect.height - 2.0).max(0.0),
        ),
        lo,
    ));
}

fn paint_scrollbars(node: &Node, list: &mut vide_scene::DisplayList) {
    let view = node.rect;
    let content = node.content_size;
    let pad = node.computed.padding;
    let inner_h = (view.height - pad.top - pad.bottom).max(0.0);
    let inner_w = (view.width - pad.left - pad.right).max(0.0);
    let color = node.resolved.theme.colors.muted.with_alpha(0.55);
    if content.height > inner_h + 0.5 && inner_h > 8.0 {
        let track = inner_h;
        let thumb_h = (track * inner_h / content.height).clamp(16.0, track);
        let max = (content.height - inner_h).max(1.0);
        let y = view.y + pad.top + (track - thumb_h) * (node.scroll.y / max);
        list.quad(Quad::new(Rect::new(view.right() - 7.0, y, 4.0, thumb_h), color).radius(2.0));
    }
    if content.width > inner_w + 0.5 && inner_w > 8.0 {
        let track = inner_w;
        let thumb_w = (track * inner_w / content.width).clamp(16.0, track);
        let max = (content.width - inner_w).max(1.0);
        let x = view.x + pad.left + (track - thumb_w) * (node.scroll.x / max);
        list.quad(Quad::new(Rect::new(x, view.bottom() - 7.0, thumb_w, 4.0), color).radius(2.0));
    }
}

pub(crate) fn destroy(tree: Shared) {
    let (id, root) = {
        let t = tree.borrow();
        (t.id, t.root)
    };
    clear_children(&tree, root);
    let (nodes, tasks) = {
        let mut t = tree.borrow_mut();
        (std::mem::take(&mut t.nodes), std::mem::take(&mut t.tasks))
    };
    let _ = TREES.try_with(|t| t.borrow_mut().remove(&id));
    drop(tasks);
    drop(nodes);
}

/// Runs `f` on a mounted widget outside any borrow of the tree.
pub(crate) fn with_widget<W: Widget, R>(
    tree: &Shared,
    key: Key,
    bits: u8,
    f: impl FnOnce(&mut W) -> R,
) -> Option<R> {
    let mut widget = tree.borrow_mut().nodes.get_mut(key)?.widget.take()?;
    let out = downcast::<W>(widget.as_mut()).map(f);
    let mut t = tree.borrow_mut();
    if let Some(node) = t.nodes.get_mut(key) {
        node.widget = Some(widget);
        if out.is_some() && bits != 0 {
            t.mark(key, bits);
        }
    }
    out
}

pub(crate) fn mount(tree: &Shared, parent: WidgetId, element: AnyElement) -> Option<Key> {
    mount_with(tree, parent.key, element, None)
}

/// Builds an element in a fresh scope that the mounted node then owns.
pub(crate) fn mount_scoped(
    tree: &Shared,
    parent: Key,
    build: impl FnOnce(Cx) -> AnyElement,
) -> Option<Key> {
    let parent_scope = tree.borrow().nodes.get(parent)?.scope.0;
    let scope = OwnedScope::child(parent_scope);
    let element = Cx::build(scope.0, build);
    mount_with(tree, parent, element, Some(scope))
}

fn mount_with(
    tree: &Shared,
    parent: Key,
    element: AnyElement,
    scope: Option<OwnedScope>,
) -> Option<Key> {
    let Desc {
        content,
        mut layout,
        bindings,
        handlers,
        shortcuts,
        children,
        handle,
        clickable,
        focusable,
        autofocus,
        role,
        test_id,
        transition,
        enter,
        exit,
        layout_animation,
        drag_region,
        window_control,
    } = *element.0;

    let mut mount_fn = None;
    let (id, scope_key): (WidgetId, ScopeKey) = {
        let mut t = tree.borrow_mut();
        let parent_scope = t.nodes.get(parent)?.scope.0;
        let scope = scope.unwrap_or_else(|| OwnedScope::child(parent_scope));
        let scope_key = scope.0;
        if parent == t.root && matches!(content, Content::Widget(_)) {
            // The top-level widget fills the window unless sized otherwise.
            layout.width = Length::Fill;
            layout.height = Length::Fill;
        }
        let mut node = Node::new(scope, Some(parent));
        node.layout = layout;
        node.handlers = handlers;
        node.shortcuts = shortcuts;
        node.role = role;
        node.test_id = test_id;
        node.transition = transition;
        node.enter = enter;
        node.exit = exit;
        node.layout_animation = layout_animation;
        node.drag_region = drag_region;
        node.window_control = window_control;
        match content {
            Content::Widget(w) => {
                node.layout.fit = !w.stretches();
                node.clickable = clickable || w.clickable() || window_control.is_some();
                node.focusable =
                    focusable.unwrap_or(clickable || w.focusable() || window_control.is_some());
                node.widget = Some(w);
            }
            Content::Fragment(m) => {
                node.fragment = true;
                mount_fn = Some(m);
            }
        }
        let key = t.nodes.insert(node);
        t.nodes[parent].children.push(key);
        t.mark(parent, LAYOUT | COMPOSE);
        t.mark(key, STYLE | LAYOUT);
        if autofocus {
            t.pending_focus.push((Some(key), true));
        }
        (t.wid(key), scope_key)
    };
    if let Some(slot) = handle {
        slot.set(Some(id));
    }
    animation::prepare_enter(tree, id.key);
    for b in bindings {
        b(tree, id, scope_key);
    }
    for child in children {
        mount(tree, id, child);
    }
    if let Some(m) = mount_fn {
        m(tree.clone(), id, scope_key);
    }
    let mut widget = tree
        .borrow_mut()
        .nodes
        .get_mut(id.key)
        .and_then(|n| n.widget.take());
    if let Some(w) = widget.as_mut() {
        let group = tree.borrow().id;
        let cx = crate::Cx::for_node(scope_key, group);
        crate::reactive::in_scope(scope_key, || w.mounted(&cx));
    }
    if let Some(node) = tree.borrow_mut().nodes.get_mut(id.key) {
        node.widget = widget;
    }
    Some(id.key)
}

pub(crate) fn clear_children(tree: &Shared, key: Key) {
    let children = tree
        .borrow()
        .nodes
        .get(key)
        .map(|n| n.children.clone())
        .unwrap_or_default();
    for c in children {
        remove(tree, c);
    }
}

/// Removes a subtree. User values are dropped outside the borrow.
pub(crate) fn remove(tree: &Shared, key: Key) {
    let _hold = reactive::hold();
    let mut dead = Vec::new();
    {
        let mut t = tree.borrow_mut();
        if key == t.root || !t.nodes.contains_key(key) {
            return;
        }
        if let Some(parent) = t.nodes[key].parent {
            t.nodes[parent].children.retain(|&c| c != key);
            t.mark(parent, LAYOUT | COMPOSE);
        }
        let mut stack = vec![key];
        while let Some(k) = stack.pop() {
            if let Some(node) = t.nodes.remove(k) {
                if t.modal == Some(k) {
                    t.modal = None;
                }
                if t.overlay == Some(k) {
                    t.overlay = None;
                }
                stack.extend(node.children.iter().copied());
                dead.push(node);
            }
        }
        let t = &mut *t;
        let nodes = &t.nodes;
        t.hovered.retain(|k| nodes.contains_key(*k));
        if t.focused.is_some_and(|k| !nodes.contains_key(k)) {
            t.focused = None;
        }
        if t.captured.is_some_and(|k| !nodes.contains_key(k)) {
            t.captured = None;
        }
        if t.pressed.is_some_and(|(k, _)| !nodes.contains_key(k)) {
            t.pressed = None;
        }
        t.needs_frame = true;
    }
    // Children first.
    while let Some(node) = dead.pop() {
        drop(node);
    }
}
