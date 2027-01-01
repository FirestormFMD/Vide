//! The context used while building an interface.

use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use vide_scene::Size;

use crate::chrome::{ChromeCapabilities, WindowChrome};
use crate::element::{AnyElement, IntoElement};
use crate::event::ShortcutConvention;
use crate::reactive::{self, Memo, OwnedScope, ScopeKey, Signal};
use crate::tasks::TaskHandle;
use crate::theme::{Breakpoint, Theme, ThemePreference};
use crate::tree;

/// Shortest interval for repeating timers.
const MIN_INTERVAL: Duration = Duration::from_millis(1);

/// Creates state, effects, timers and background work owned by part of the
/// interface.
///
/// Everything created through a `Cx` is freed when the widget it belongs to
/// is removed. A `Cx` is cheap to clone and can be moved into handlers. Inside event handlers, [`Cx::current`] gives the context of
/// the widget handling the event.
///
/// ```
/// use vide_core::Cx;
///
/// let cx = Cx::new();
/// let name = cx.signal(String::from("Ada"));
/// let greeting = cx.memo(move || format!("Hello, {}", name.get()));
/// assert_eq!(greeting.get(), "Hello, Ada");
/// ```
pub struct Cx {
    scope: ScopeKey,
    pub(crate) group: u64,
    _owned: Option<Rc<OwnedScope>>,
    _marker: PhantomData<*const ()>,
}

impl fmt::Debug for Cx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cx").finish_non_exhaustive()
    }
}

impl Cx {
    /// Creates a standalone context, useful for tests and examples.
    ///
    /// Its signals are freed when it is dropped. Timers and background work
    /// started here never run, because no window drives them.
    pub fn new() -> Self {
        let owned = OwnedScope::root(0);
        Self {
            scope: owned.0,
            group: 0,
            _owned: Some(Rc::new(owned)),
            _marker: PhantomData,
        }
    }

    /// Returns the context of the code running now.
    ///
    /// In an event handler this belongs to the widget handling the event,
    /// so work started here stops if that widget is removed. Keep the `Cx`
    /// from an outer builder to outlive it.
    pub fn current() -> Self {
        let (scope, group) = reactive::current_scope();
        Self {
            scope,
            group,
            _owned: None,
            _marker: PhantomData,
        }
    }

    pub(crate) fn build<E: IntoElement>(
        scope: ScopeKey,
        build: impl FnOnce(Cx) -> E,
    ) -> AnyElement {
        reactive::in_scope(scope, || build(Cx::current()).into_element())
    }

    /// Context for a widget that is already mounted.
    pub(crate) fn for_node(scope: ScopeKey, group: u64) -> Self {
        Self {
            scope,
            group,
            _owned: None,
            _marker: PhantomData,
        }
    }

    /// Creates a [`Signal`] holding `value`.
    pub fn signal<T: 'static>(&self, value: T) -> Signal<T> {
        reactive::in_scope(self.scope, || Signal::new(value))
    }

    /// Creates a [`Memo`] that derives a value from signals.
    pub fn memo<T: PartialEq + 'static>(&self, f: impl Fn() -> T + 'static) -> Memo<T> {
        reactive::in_scope(self.scope, || Memo::new(f))
    }

    /// Runs `f` now and again whenever a signal it read changes.
    ///
    /// Prefer bindings and memos. Effects suit side effects such as saving
    /// or logging.
    pub fn effect(&self, f: impl FnMut() + 'static) {
        reactive::effect_in(self.scope, f);
    }

    /// Runs `f` when this context's widget is removed.
    pub fn on_cleanup(&self, f: impl FnOnce() + 'static) {
        reactive::on_cleanup(self.scope, f);
    }

    /// Runs `f` once after `delay`.
    pub fn after(&self, delay: Duration, f: impl FnOnce() + 'static) -> TaskHandle {
        let mut f = Some(f);
        self.timer(delay, None, move || {
            if let Some(f) = f.take() {
                f();
            }
        })
    }

    /// Runs `f` repeatedly, every `interval`.
    pub fn every(&self, interval: Duration, f: impl FnMut() + 'static) -> TaskHandle {
        let interval = interval.max(MIN_INTERVAL);
        self.timer(interval, Some(interval), f)
    }

    fn timer(
        &self,
        delay: Duration,
        every: Option<Duration>,
        f: impl FnMut() + 'static,
    ) -> TaskHandle {
        let flag = reactive::cancel_flag(self.scope);
        if let Some(t) = tree::lookup(self.group)
            && let Ok(mut t) = t.try_borrow_mut()
        {
            let due = t.now.saturating_add(delay);
            t.tasks
                .add_timer(due, every, self.scope, flag.clone(), Box::new(f));
        }
        TaskHandle(flag)
    }

    /// Runs `work` on a background thread and passes its result to `done`
    /// on the UI thread.
    ///
    /// If this context's widget is removed first, or `work` panics, `done`
    /// is never called.
    ///
    /// ```
    /// use vide_core::Cx;
    ///
    /// let cx = Cx::new();
    /// let total = cx.signal(0u64);
    /// cx.spawn(|| (1..=1000).sum(), move |sum| total.set(sum));
    /// ```
    pub fn spawn<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(T) + 'static,
    ) -> TaskHandle {
        let flag = reactive::cancel_flag(self.scope);
        if let Some(t) = tree::lookup(self.group)
            && let Ok(mut t) = t.try_borrow_mut()
        {
            t.tasks.spawn(self.scope, flag.clone(), work, done);
        }
        TaskHandle(flag)
    }

    /// Returns which modifier primary shortcuts use in this window.
    pub fn shortcut_convention(&self) -> ShortcutConvention {
        tree::lookup(self.group)
            .and_then(|t| t.try_borrow().ok().map(|t| t.convention))
            .unwrap_or_default()
    }

    /// Current window size in logical pixels. Reading it inside a binding
    /// or memo updates that binding when the window is resized.
    pub fn window_size(&self) -> Size {
        tree::lookup(self.group)
            .and_then(|t| {
                t.try_borrow()
                    .ok()
                    .and_then(|t| t.size_signal.map(|s| s.get()))
            })
            .unwrap_or(Size::new(800.0, 600.0))
    }

    /// Width class of the window. See [`Breakpoint`].
    pub fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.window_size().width)
    }

    /// The active theme. Reading it inside a binding updates when the theme changes.
    pub fn theme(&self) -> Theme {
        tree::lookup(self.group)
            .and_then(|t| {
                t.try_borrow()
                    .ok()
                    .and_then(|t| t.theme_signal.map(|s| s.get()).or(Some(t.theme)))
            })
            .unwrap_or_default()
    }

    /// Chooses a built-in theme, or the operating-system theme, for this window.
    pub fn set_theme_preference(&self, preference: ThemePreference) {
        if let Some(tree) = tree::lookup(self.group) {
            crate::ui::apply_theme_preference(&tree, preference);
        }
    }

    /// Window chrome state. Reading it inside a binding updates when the
    /// window is focused, maximized or resized into fullscreen.
    pub fn chrome(&self) -> WindowChrome {
        tree::lookup(self.group)
            .and_then(|t| {
                t.try_borrow()
                    .ok()
                    .and_then(|t| t.chrome_signal.map(|s| s.get()).or(Some(t.chrome)))
            })
            .unwrap_or_default()
    }

    /// What this platform supports for custom window chrome.
    pub fn chrome_capabilities(&self) -> ChromeCapabilities {
        ChromeCapabilities::current()
    }

    /// Replaces the active theme with `theme`.
    ///
    /// A later system theme change does not override this until
    /// [`set_theme_preference`](Self::set_theme_preference) is called again.
    pub fn set_theme(&self, theme: Theme) {
        if let Some(tree) = tree::lookup(self.group) {
            crate::ui::apply_theme(&tree, theme);
            tree.borrow_mut().theme_locked = true;
        }
    }

    /// Returns the clipboard text, if the clipboard holds any.
    pub fn clipboard_text(&self) -> Option<String> {
        tree::lookup(self.group).and_then(|t| t.try_borrow().ok().and_then(|t| t.clipboard.text()))
    }

    /// Writes text to the clipboard.
    pub fn set_clipboard_text(&self, text: &str) {
        if let Some(t) = tree::lookup(self.group)
            && let Ok(t) = t.try_borrow()
        {
            t.clipboard.set_text(text);
        }
    }
}

impl Clone for Cx {
    fn clone(&self) -> Self {
        Self {
            scope: self.scope,
            group: self.group,
            _owned: self._owned.clone(),
            _marker: PhantomData,
        }
    }
}

impl Default for Cx {
    fn default() -> Self {
        Self::new()
    }
}
