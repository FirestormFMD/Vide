//! Headless interaction testing.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use vide_core::{
    Cx, FrameStats, InputEvent, IntoElement, Key, Modifiers, PointerButton, Role, Shortcut,
    ShortcutConvention, Ui, UiConfig, WidgetInfo,
};
use vide_scene::{DisplayList, Point, Size};

use crate::{Image, ScreenshotHarness, TestError};

/// A widget tree running without a window or GPU.
///
/// Build the interface with the same function the app passes to its window,
/// then find widgets by role and label and drive them with input. Every
/// action settles the tree before returning. Time only moves when
/// [`advance`](Self::advance) is called.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
///
/// let mut ui = TestUi::new(|cx| {
///     let on = cx.signal(false);
///     column().child(
///         row()
///             .size(80, 30)
///             .label(move || if on.get() { "On" } else { "Off" })
///             .on_click(move |_| on.toggle()),
///     )
/// });
/// ui.click("Off");
/// assert!(ui.exists("On"));
/// ```
#[derive(Debug)]
pub struct TestUi {
    ui: Ui,
    now: Duration,
    convention: ShortcutConvention,
    list: DisplayList,
}

impl TestUi {
    /// Builds an 800 × 600 interface at scale 1 using only the bundled font.
    pub fn new<E: IntoElement>(build: impl FnOnce(Cx) -> E) -> Self {
        Self::with_size(800.0, 600.0, build)
    }

    /// Builds an interface of the given size in logical pixels.
    pub fn with_size<E: IntoElement>(width: f32, height: f32, build: impl FnOnce(Cx) -> E) -> Self {
        Self::with_config(
            UiConfig {
                size: Size::new(width, height),
                ..UiConfig::default()
            },
            build,
        )
    }

    /// Builds an interface with custom settings.
    pub fn with_config<E: IntoElement>(config: UiConfig, build: impl FnOnce(Cx) -> E) -> Self {
        let convention = config.shortcuts;
        let now = config.now;
        let mut ui = Ui::new(config, build);
        let list = ui.frame().clone();
        Self {
            ui,
            now,
            convention,
            list,
        }
    }

    /// Applies changes made outside of input, such as setting a signal.
    pub fn settle(&mut self) {
        self.ui.advance(self.now);
        if self.ui.needs_frame() {
            self.list = self.ui.frame().clone();
        }
    }

    /// Sends a raw input event.
    pub fn send(&mut self, event: InputEvent) {
        self.ui.dispatch(event);
        self.settle();
    }

    /// Returns every visible widget in tree order.
    pub fn widgets(&mut self) -> Vec<WidgetInfo> {
        self.settle();
        self.ui.widgets()
    }

    fn search(&mut self, what: &str, pred: impl Fn(&WidgetInfo) -> bool) -> WidgetInfo {
        let found: Vec<_> = self.widgets().into_iter().filter(|w| pred(w)).collect();
        match found.len() {
            1 => found.into_iter().next().expect("one match"),
            0 => panic!("no widget matches {what}\n{}", self.dump()),
            n => panic!("{n} widgets match {what}\n{}", self.dump()),
        }
    }

    /// Finds the one widget with this label.
    ///
    /// # Panics
    ///
    /// Panics, listing the tree, unless exactly one widget matches.
    pub fn get(&mut self, label: &str) -> WidgetInfo {
        self.search(&format!("label {label:?}"), |w| {
            w.accessibility.label == label
        })
    }

    /// Finds the one widget with this role and label.
    ///
    /// # Panics
    ///
    /// Panics, listing the tree, unless exactly one widget matches.
    pub fn by_role(&mut self, role: Role, label: &str) -> WidgetInfo {
        self.search(&format!("{role:?} {label:?}"), |w| {
            w.accessibility.role == role && w.accessibility.label == label
        })
    }

    /// Finds the one widget given this identifier with `.id(..)`.
    ///
    /// # Panics
    ///
    /// Panics, listing the tree, unless exactly one widget matches.
    pub fn by_id(&mut self, id: &str) -> WidgetInfo {
        self.search(&format!("id {id:?}"), |w| w.test_id.as_deref() == Some(id))
    }

    /// Returns every widget with this role.
    pub fn all(&mut self, role: Role) -> Vec<WidgetInfo> {
        self.widgets()
            .into_iter()
            .filter(|w| w.accessibility.role == role)
            .collect()
    }

    /// Returns the labels of every widget with this role.
    pub fn labels(&mut self, role: Role) -> Vec<String> {
        self.all(role)
            .into_iter()
            .map(|w| w.accessibility.label)
            .collect()
    }

    /// Returns `true` if any widget has this label.
    pub fn exists(&mut self, label: &str) -> bool {
        self.widgets()
            .iter()
            .any(|w| w.accessibility.label == label)
    }

    /// Returns the focused widget, if any.
    pub fn focused(&mut self) -> Option<WidgetInfo> {
        self.settle();
        self.ui.focused()
    }

    /// Clicks the center of the widget with this label.
    pub fn click(&mut self, label: &str) {
        let w = self.get(label);
        self.click_at(w.bounds.center());
    }

    /// Clicks the center of a widget found earlier.
    pub fn click_on(&mut self, widget: &WidgetInfo) {
        self.settle();
        let Some(w) = self.ui.widget(widget.id) else {
            panic!("that widget was removed\n{}", self.dump());
        };
        self.click_at(w.bounds.center());
    }

    /// Clicks at a point in the window.
    pub fn click_at(&mut self, at: impl Into<Point>) {
        self.send(InputEvent::PointerMoved(at.into()));
        self.send(InputEvent::PointerDown(PointerButton::Primary));
        self.send(InputEvent::PointerUp(PointerButton::Primary));
    }

    /// Moves the pointer over the widget with this label.
    pub fn hover(&mut self, label: &str) {
        let w = self.get(label);
        self.send(InputEvent::PointerMoved(w.bounds.center()));
    }

    /// Presses at `from`, moves to `to` and releases.
    pub fn drag(&mut self, from: impl Into<Point>, to: impl Into<Point>) {
        let (a, b) = (from.into(), to.into());
        self.send(InputEvent::PointerMoved(a));
        self.send(InputEvent::PointerDown(PointerButton::Primary));
        for i in 1..=4 {
            let t = i as f32 / 4.0;
            self.send(InputEvent::PointerMoved(Point::new(
                a.x + (b.x - a.x) * t,
                a.y + (b.y - a.y) * t,
            )));
        }
        self.send(InputEvent::PointerUp(PointerButton::Primary));
    }

    /// Scrolls by `delta` logical pixels at the current pointer position.
    pub fn scroll(&mut self, delta: impl Into<Point>) {
        self.send(InputEvent::Wheel(delta.into()));
    }

    /// Presses and releases a key.
    pub fn key(&mut self, key: impl Into<Key>) {
        self.shortcut(Shortcut::new(key));
    }

    /// Types `text` into the focused widget.
    pub fn type_text(&mut self, text: &str) {
        self.send(InputEvent::Text(vide_core::TextInputEvent {
            text: text.to_owned(),
            modifiers: Modifiers::NONE,
        }));
    }

    /// Presses and releases a shortcut.
    pub fn shortcut(&mut self, shortcut: Shortcut) {
        let key = shortcut.key();
        self.ui.dispatch(InputEvent::ModifiersChanged(
            shortcut.modifiers(self.convention),
        ));
        self.send(InputEvent::KeyDown { key, repeat: false });
        self.send(InputEvent::KeyUp(key));
        self.send(InputEvent::ModifiersChanged(Modifiers::NONE));
    }

    /// Moves the clock forward, firing due timers.
    pub fn advance(&mut self, by: Duration) {
        self.now += by;
        self.settle();
    }

    /// Waits for background work to finish and delivers its results.
    ///
    /// # Panics
    ///
    /// Panics if work is still running after ten seconds.
    pub fn wait_for_tasks(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.settle();
            if self.ui.pending_tasks() == 0 {
                return;
            }
            assert!(Instant::now() < deadline, "background tasks did not finish");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Resizes the interface.
    pub fn resize(&mut self, width: f32, height: f32) {
        let scale = self.ui.scale();
        self.ui.resize(Size::new(width, height), scale);
        self.settle();
    }

    /// Returns counters for the most recent frame.
    pub fn stats(&self) -> FrameStats {
        self.ui.stats()
    }

    /// Returns what the interface currently draws.
    pub fn display_list(&mut self) -> &DisplayList {
        self.settle();
        &self.list
    }

    /// Returns the underlying [`Ui`].
    pub fn ui(&mut self) -> &mut Ui {
        &mut self.ui
    }

    /// Renders the interface to an image.
    ///
    /// # Errors
    ///
    /// Fails if rendering fails.
    pub fn screenshot(&mut self, harness: &ScreenshotHarness) -> Result<Image, TestError> {
        let size = self.ui.size().to_physical(self.ui.scale());
        harness.capture(self.display_list(), size)
    }

    /// Describes the visible tree, one widget per line.
    pub fn dump(&mut self) -> String {
        let mut out = String::new();
        for w in self.widgets() {
            let r = w.bounds;
            let _ = write!(out, "{}{:?}", "  ".repeat(w.depth), w.accessibility.role);
            if !w.accessibility.label.is_empty() {
                let _ = write!(out, " {:?}", w.accessibility.label);
            }
            if let Some(id) = &w.test_id {
                let _ = write!(out, " #{id}");
            }
            let _ = write!(
                out,
                " [{:.0}, {:.0}, {:.0}x{:.0}]",
                r.x, r.y, r.width, r.height
            );
            if w.state.focused {
                out.push_str(" focused");
            }
            if w.state.disabled {
                out.push_str(" disabled");
            }
            out.push('\n');
        }
        out
    }
}
