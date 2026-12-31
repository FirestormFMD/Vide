use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vide_core::{AccessAction, Clipboard, ColorScheme, Cursor, InputEvent, Key, Ui, UiConfig};
use vide_platform::{EventContext, EventHandler, Window, WindowEvent, WindowId};
use vide_scene::{DisplayList, PhysicalSize, Size};
use vide_text::TextSystem;
use vide_vulkan::{FrameStatus, Renderer, RendererConfig, Validation, ValidationLog, WindowTarget};

use crate::app::Content;
use crate::canvas::Painter;
use crate::input;
use crate::testing::LifecycleReport;
use crate::{App, Canvas, Color, Error, Result};

pub(crate) fn run(app: App, self_test: bool) -> Result<LifecycleReport> {
    app.validate()?;
    let text = if app.fonts.is_empty() && app.contents.is_empty() {
        None
    } else {
        let mut text = TextSystem::new();
        for font in &app.fonts {
            text.add_font(font.to_vec())
                .map_err(|e| Error::Font(e.to_string()))?;
        }
        Some(Rc::new(RefCell::new(text)))
    };
    let mut runner = Runner {
        app,
        text,
        clipboard: vide_platform::SystemClipboard::new(),
        windows: Vec::new(),
        renderer: None,
        error: None,
        log: None,
        test: self_test.then(SelfTest::new),
        epoch: Instant::now(),
    };
    vide_platform::run(&mut runner)?;
    runner.shutdown();
    if let Some(error) = runner.error {
        return Err(error);
    }
    let mut report = runner.test.map(|t| t.report).unwrap_or_default();
    if let Some(log) = runner.log {
        report.validation_enabled = log.is_enabled();
        report.validation_errors = log.errors();
    }
    Ok(report)
}

struct OpenWindow {
    // The target is declared first so it is dropped before the window.
    target: WindowTarget,
    window: Window,
    list: DisplayList,
    painter: Option<Painter>,
    ui: Option<Ui>,
    cursor: Cursor,
    redraw_pending: bool,
    background: Color,
    requested: PhysicalSize,
    /// Size and scale `list` was painted for.
    painted: Option<(PhysicalSize, f32)>,
}

struct Runner {
    app: App,
    text: Option<Rc<RefCell<TextSystem>>>,
    clipboard: Option<vide_platform::SystemClipboard>,
    windows: Vec<OpenWindow>,
    renderer: Option<Renderer>,
    error: Option<Error>,
    log: Option<ValidationLog>,
    test: Option<SelfTest>,
    epoch: Instant,
}

impl OpenWindow {
    fn sync_ui(&mut self) {
        if let Some(ui) = &mut self.ui
            && !self.requested.is_empty()
        {
            let scale = self.window.scale_factor() as f32;
            ui.resize(Size::from_physical(self.requested, scale), scale);
        }
    }

    /// Asks for a frame only if the widget tree changed.
    fn schedule(&mut self) {
        let Some(ui) = &self.ui else { return };
        let cursor = ui.cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            self.window.set_cursor(input::cursor(cursor));
        }
        if !self.redraw_pending && !self.requested.is_empty() && ui.needs_frame() {
            self.redraw_pending = true;
            self.window.request_redraw();
        }
    }
}

impl Runner {
    fn open_windows(&mut self, cx: &EventContext<'_>) -> Result<()> {
        let contents = std::mem::take(&mut self.app.contents);
        for (options, content) in self.app.windows.iter().zip(contents) {
            let window = cx.create_window(&options.config)?;
            let renderer = match &self.renderer {
                Some(renderer) => renderer,
                None => {
                    let mut config = RendererConfig {
                        app_name: self.app.name.clone(),
                        power_preference: self.app.power_preference,
                        validation: Validation::default(),
                        pipeline_cache_dir: if self.app.pipeline_cache {
                            vide_platform::cache_dir(&self.app.name)
                        } else {
                            None
                        },
                    };
                    if self.test.is_some() {
                        let required = std::env::var("VIDE_REQUIRE_GPU")
                            .is_ok_and(|v| !v.is_empty() && v != "0");
                        config.validation = if required {
                            Validation::Required
                        } else {
                            Validation::IfAvailable
                        };
                    }
                    let renderer = Renderer::new_for_window(&config, &window)?;
                    self.log = Some(renderer.validation_log());
                    self.renderer.insert(renderer)
                }
            };
            let target = renderer.create_window_target(&window)?;
            let (painter, ui) = match content {
                Content::Canvas(p) => (Some(p), None),
                Content::Widgets(build) => {
                    let scale = window.scale_factor() as f32;
                    let pixels = window.inner_size();
                    let waker = cx.waker();
                    let config = UiConfig {
                        size: if pixels.is_empty() {
                            options.inner_size()
                        } else {
                            Size::from_physical(pixels, scale)
                        },
                        scale,
                        background: options.background,
                        text: self.text.clone(),
                        shortcuts: input::convention(),
                        waker: Some(Arc::new(move || waker.wake())),
                        now: self.epoch.elapsed(),
                        theme: options.theme,
                        system_scheme: window.theme().map(|scheme| match scheme {
                            vide_platform::ColorScheme::Light => ColorScheme::Light,
                            vide_platform::ColorScheme::Dark => ColorScheme::Dark,
                        }),
                        clipboard: self
                            .clipboard
                            .clone()
                            .map(|clip| Rc::new(OsClipboard(clip)) as Rc<dyn Clipboard>),
                        reduced_motion: vide_platform::reduced_motion(),
                    };
                    (None, Some(Ui::new(config, build.0)))
                }
            };
            window.request_redraw();
            self.windows.push(OpenWindow {
                target,
                requested: window.inner_size(),
                window,
                list: DisplayList::new(options.background),
                painter,
                ui,
                cursor: Cursor::Default,
                redraw_pending: true,
                background: options.background,
                painted: None,
            });
        }
        Ok(())
    }

    fn draw(&mut self, index: usize) -> Result<()> {
        let open = &mut self.windows[index];
        open.redraw_pending = false;
        open.sync_ui();
        if open.ui.is_some() {
            let before = open.ui.as_ref().expect("ui").stats().frames;
            open.list = open.ui.as_mut().expect("ui").frame().clone();
            if let Some(test) = &mut self.test {
                test.report.ui_frames += open.ui.as_ref().expect("ui").stats().frames - before;
            }
            sync_ime(open);
            let scale = open.window.scale_factor() as f32;
            if let Some(ui) = &open.ui {
                open.window
                    .update_accessibility(&crate::access::snapshot(ui.accessibility_tree(), scale));
            }
        }
        if let (Some(painter), Some(text)) = (&open.painter, &self.text) {
            let scale = open.window.scale_factor() as f32;
            let key = (open.requested, scale);
            if !open.requested.is_empty() && open.painted != Some(key) {
                let canvas =
                    Canvas::for_pixels(open.requested, scale, open.background, text.clone());
                open.list = painter.paint(canvas);
                open.painted = Some(key);
            }
        }
        match open.target.render(&open.list)? {
            FrameStatus::Presented => {
                if let Some(test) = &mut self.test {
                    test.presented(index, open.target.size());
                }
            }
            FrameStatus::Retry => open.window.request_redraw(),
            FrameStatus::Hidden => {}
        }
        Ok(())
    }

    fn handle(&mut self, cx: &EventContext<'_>, id: WindowId, event: WindowEvent) -> Result<()> {
        let Some(index) = self.windows.iter().position(|w| w.window.id() == id) else {
            return Ok(());
        };
        match event {
            WindowEvent::CloseRequested => {
                self.windows.remove(index);
                if self.windows.is_empty() {
                    cx.exit();
                }
            }
            WindowEvent::Resized(size) => {
                self.windows[index].target.resize(size);
                self.windows[index].requested = size;
                // Draw now: some platforms hold back redraw events during a
                // live resize.
                self.draw(index)?;
            }
            WindowEvent::ScaleFactorChanged(_) => {
                let open = &mut self.windows[index];
                open.requested = open.window.inner_size();
                open.target.resize(open.requested);
                open.sync_ui();
                open.window.request_redraw();
            }
            WindowEvent::Occluded(false) => self.windows[index].window.request_redraw(),
            WindowEvent::RedrawRequested => self.draw(index)?,
            WindowEvent::ThemeChanged(scheme) => {
                if let Some(ui) = &mut self.windows[index].ui {
                    ui.set_system_scheme(Some(match scheme {
                        vide_platform::ColorScheme::Light => ColorScheme::Light,
                        vide_platform::ColorScheme::Dark => ColorScheme::Dark,
                    }));
                }
            }
            WindowEvent::Accessibility(request) => {
                if let Some(ui) = &mut self.windows[index].ui {
                    match request {
                        vide_platform::AccessRequest::Initialize => {}
                        vide_platform::AccessRequest::Focus(id) => {
                            ui.accessibility_action(id, AccessAction::Focus);
                        }
                        vide_platform::AccessRequest::Click(id) => {
                            ui.accessibility_action(id, AccessAction::Click);
                        }
                    }
                }
                self.windows[index].window.request_redraw();
            }
            other => {
                if let (Some(event), Some(ui)) =
                    (input::translate(other), &mut self.windows[index].ui)
                {
                    ui.advance(self.epoch.elapsed());
                    ui.dispatch(event);
                    sync_ime(&mut self.windows[index]);
                }
            }
        }
        Ok(())
    }

    /// Runs timers and finished tasks, schedules redraws and returns the
    /// next deadline.
    fn pump(&mut self) -> Option<Instant> {
        let now = self.epoch.elapsed();
        let mut next: Option<Duration> = None;
        for open in &mut self.windows {
            if let Some(ui) = &mut open.ui {
                ui.advance(now);
                if let Some(due) = ui.next_timer() {
                    next = Some(next.map_or(due, |n| n.min(due)));
                }
            }
            open.schedule();
        }
        next.and_then(|d| self.epoch.checked_add(d))
    }

    fn fail(&mut self, cx: &EventContext<'_>, error: Error) {
        tracing::error!("{error}");
        self.shutdown();
        if self.app.error_dialog
            && self.test.is_none()
            && let Error::GraphicsUnsupported { reason, hint } = &error
        {
            vide_platform::show_error_dialog(
                &format!("{} cannot start", self.app.name),
                &format!("{reason}.\n\n{hint}"),
            );
        }
        self.error = Some(error);
        cx.exit();
    }

    fn shutdown(&mut self) {
        self.windows.clear();
        self.renderer = None;
        self.clipboard = None;
    }

    fn step_test(&mut self, cx: &EventContext<'_>) -> Result<()> {
        let Some(test) = &mut self.test else {
            return Ok(());
        };
        cx.wake_at(Some(test.deadline));
        if Instant::now() >= test.deadline {
            return Err(Error::Render(format!(
                "lifecycle test timed out in stage {:?}",
                test.stage
            )));
        }
        let Some(first) = self.windows.first_mut() else {
            return Ok(());
        };
        match test.stage {
            Stage::Opening if test.seen.iter().all(|&s| s) && !test.seen.is_empty() => {
                test.stage = Stage::Resizing;
                test.initial = first.target.size();
                let config = &self.app.windows[0].config;
                if let Some(size) = first
                    .window
                    .request_inner_size(config.width + 120, config.height + 80)
                {
                    first.target.resize(size);
                    first.requested = size;
                }
                first.window.request_redraw();
            }
            Stage::Resizing if test.report.resized => {
                if first.ui.is_some() {
                    test.stage = Stage::Interacting;
                    test.mark = test.report.ui_frames;
                    if let Some(ui) = &mut first.ui {
                        for key in [Key::Tab, Key::Enter] {
                            ui.dispatch(InputEvent::KeyDown { key, repeat: false });
                            ui.dispatch(InputEvent::KeyUp(key));
                        }
                    }
                    first.schedule();
                } else {
                    test.stage = Stage::Closing;
                    self.close_all(cx)?;
                }
            }
            Stage::Interacting if test.report.ui_frames > test.mark => {
                test.stage = Stage::Settling;
                test.until = Instant::now() + Duration::from_millis(300);
                cx.wake_at(Some(test.until));
            }
            Stage::Settling | Stage::Idle if Instant::now() < test.until => {
                cx.wake_at(Some(test.until));
            }
            Stage::Settling => {
                test.stage = Stage::Idle;
                test.mark = test.report.ui_frames;
                test.until = Instant::now() + Duration::from_millis(400);
                cx.wake_at(Some(test.until));
            }
            Stage::Idle => {
                test.report.idle_frames = (test.report.ui_frames - test.mark) as u32;
                test.stage = Stage::Closing;
                self.close_all(cx)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn close_all(&mut self, cx: &EventContext<'_>) -> Result<()> {
        {
            let ids: Vec<_> = self.windows.iter().map(|w| w.window.id()).collect();
            for id in ids {
                self.handle(cx, id, WindowEvent::CloseRequested)?;
            }
        }
        Ok(())
    }
}

struct OsClipboard(vide_platform::SystemClipboard);

impl Clipboard for OsClipboard {
    fn text(&self) -> Option<String> {
        self.0.text()
    }

    fn set_text(&self, text: &str) {
        self.0.set_text(text);
    }
}

fn sync_ime(open: &mut OpenWindow) {
    let Some(ui) = &open.ui else { return };
    if let Some(area) = ui.ime() {
        open.window.set_ime_allowed(true);
        open.window.set_ime_cursor_area(area);
    } else {
        open.window.set_ime_allowed(false);
    }
}

impl EventHandler for Runner {
    fn start(&mut self, cx: &EventContext<'_>) {
        if let Some(test) = &mut self.test {
            test.seen = vec![false; self.app.windows.len()];
        }
        if let Err(e) = self.open_windows(cx) {
            self.fail(cx, e);
        }
    }

    fn window_event(&mut self, cx: &EventContext<'_>, window: WindowId, event: WindowEvent) {
        if let Err(e) = self.handle(cx, window, event) {
            self.fail(cx, e);
        }
    }

    fn about_to_wait(&mut self, cx: &EventContext<'_>) {
        let next = self.pump();
        if self.test.is_none() {
            cx.wake_at(next);
        }
        if let Err(e) = self.step_test(cx) {
            self.fail(cx, e);
        }
    }

    fn exit(&mut self) {
        self.shutdown();
    }
}

#[derive(Debug, PartialEq)]
enum Stage {
    Opening,
    Resizing,
    Interacting,
    Settling,
    Idle,
    Closing,
}

struct SelfTest {
    stage: Stage,
    seen: Vec<bool>,
    initial: PhysicalSize,
    deadline: Instant,
    until: Instant,
    mark: u64,
    report: LifecycleReport,
}

impl SelfTest {
    fn new() -> Self {
        Self {
            stage: Stage::Opening,
            seen: Vec::new(),
            initial: PhysicalSize::default(),
            deadline: Instant::now() + Duration::from_secs(30),
            until: Instant::now(),
            mark: 0,
            report: LifecycleReport::default(),
        }
    }

    fn presented(&mut self, index: usize, size: PhysicalSize) {
        self.report.frames_presented += 1;
        if let Some(seen) = self.seen.get_mut(index) {
            *seen = true;
        }
        if self.stage == Stage::Resizing && index == 0 && size != self.initial {
            self.report.resized = true;
        }
    }
}
