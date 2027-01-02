use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vide_core::{
    AccessAction, Clipboard, ColorScheme, Cursor, Decorations, InputEvent, Key, Ui, UiConfig,
    WindowChrome, WindowCommand, WindowShadow,
};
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
        recoveries: 0,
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
    target: Option<WindowTarget>,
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
    decorations: Decorations,
    resizable: bool,
    shadow: Option<WindowShadow>,
    pointer: vide_scene::Point,
    drag_armed: Option<vide_scene::Point>,
    last_drag_press: Option<Instant>,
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
    recoveries: u32,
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
                        decorations: options.decorations,
                    };
                    let build = build.0;
                    (
                        None,
                        Some(Ui::new(config, move |cx| {
                            vide_widgets::chrome_shell(build(cx))
                        })),
                    )
                }
            };
            window.set_visible(true);
            window.request_redraw();
            self.windows.push(OpenWindow {
                target: Some(target),
                requested: window.inner_size(),
                window,
                list: DisplayList::new(options.background),
                painter,
                ui,
                cursor: Cursor::Default,
                redraw_pending: true,
                background: options.background,
                painted: None,
                decorations: options.decorations,
                resizable: options.config.resizable,
                shadow: options.shadow,
                pointer: vide_scene::Point::ZERO,
                drag_armed: None,
                last_drag_press: None,
            });
        }
        for index in 0..self.windows.len() {
            self.sync_chrome(index);
        }
        Ok(())
    }

    fn draw(&mut self, index: usize) -> Result<()> {
        // The swapchain may appear or be rebuilt after the last sync.
        self.sync_chrome(index);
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
                open.window.set_maximize_button(
                    ui.maximize_button().map(|r| (r.x, r.y, r.width, r.height)),
                );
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
        let Some(target) = open.target.as_mut() else {
            return Ok(());
        };
        match target.render(&open.list)? {
            FrameStatus::Presented => {
                if let Some(test) = &mut self.test {
                    test.presented(index, target.size());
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
                if let Some(target) = self.windows[index].target.as_mut() {
                    target.resize(size);
                }
                self.windows[index].requested = size;
                // Draw now: some platforms hold back redraw events during a
                // live resize.
                self.sync_chrome(index);
                self.draw(index)?;
            }
            WindowEvent::Focused(focused) => {
                if let Some(ui) = &mut self.windows[index].ui {
                    ui.dispatch(InputEvent::WindowFocus(focused));
                }
                self.sync_chrome(index);
                self.windows[index].window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged(_) => {
                let open = &mut self.windows[index];
                open.requested = open.window.inner_size();
                if let Some(target) = open.target.as_mut() {
                    target.resize(open.requested);
                }
                open.sync_ui();
                self.sync_chrome(index);
                self.windows[index].window.request_redraw();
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
                if self.handle_chrome_pointer(index, &other) {
                    self.apply_window_command(index, cx)?;
                    return Ok(());
                }
                if let (Some(event), Some(ui)) =
                    (input::translate(other), &mut self.windows[index].ui)
                {
                    ui.advance(self.epoch.elapsed());
                    ui.dispatch(event);
                    sync_ime(&mut self.windows[index]);
                }
                self.apply_window_command(index, cx)?;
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

    fn sync_chrome(&mut self, index: usize) {
        let open = &mut self.windows[index];
        let Some(ui) = open.ui.as_mut() else { return };
        let insets = open.window.safe_insets();
        let maximized = open.window.is_maximized();
        let fullscreen = open.window.is_fullscreen();
        let transparent = open.target.as_ref().is_some_and(WindowTarget::transparent);
        let shadow = client_shadow(open.decorations, transparent, open.shadow);
        let chrome = WindowChrome {
            decorations: open.decorations,
            focused: open.window.has_focus(),
            maximized,
            fullscreen,
            safe_insets: vide_core::Insets {
                top: insets.top,
                right: insets.right,
                bottom: insets.bottom,
                left: insets.left,
            },
            ..WindowChrome::default()
        };
        let shadow = shadow.filter(|_| !maximized && !fullscreen);
        ui.set_chrome(chrome.with_shadow(shadow));
    }

    fn handle_chrome_pointer(&mut self, index: usize, event: &WindowEvent) -> bool {
        let open = &mut self.windows[index];
        if matches!(open.decorations, Decorations::Native) {
            return false;
        }
        match event {
            WindowEvent::PointerMoved { x, y } => {
                open.pointer = vide_scene::Point::new(*x, *y);
                if let Some(start) = open.drag_armed {
                    let dx = open.pointer.x - start.x;
                    let dy = open.pointer.y - start.y;
                    if dx * dx + dy * dy >= 16.0 {
                        open.drag_armed = None;
                        open.window.drag();
                        return true;
                    }
                }
                false
            }
            WindowEvent::PointerButton {
                button: vide_platform::MouseButtonKind::Left,
                pressed: true,
            } => {
                let Some(ui) = open.ui.as_ref() else {
                    return false;
                };
                let mut chrome = ui.chrome();
                chrome.maximized = open.window.is_maximized();
                chrome.fullscreen = open.window.is_fullscreen();
                if open.resizable
                    && let Some(edge) = chrome.resize_edge(ui.size(), open.pointer)
                {
                    open.drag_armed = None;
                    open.window.drag_resize(platform_edge(edge));
                    return true;
                }
                if ui.wants_drag(open.pointer) {
                    let now = Instant::now();
                    let double = open
                        .last_drag_press
                        .is_some_and(|prev| now.duration_since(prev) <= Duration::from_millis(400));
                    open.last_drag_press = Some(now);
                    if double {
                        open.drag_armed = None;
                        open.window.set_maximized(!open.window.is_maximized());
                    } else {
                        open.drag_armed = Some(open.pointer);
                    }
                    return true;
                }
                false
            }
            WindowEvent::PointerButton {
                button: vide_platform::MouseButtonKind::Left,
                pressed: false,
            } => {
                open.drag_armed = None;
                false
            }
            WindowEvent::PointerButton {
                button: vide_platform::MouseButtonKind::Right,
                pressed: true,
            } => {
                let Some(ui) = open.ui.as_ref() else {
                    return false;
                };
                if ui.wants_drag(open.pointer) {
                    open.window.show_window_menu(open.pointer.x, open.pointer.y);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn apply_window_command(&mut self, index: usize, cx: &EventContext<'_>) -> Result<()> {
        let command = self.windows[index]
            .ui
            .as_mut()
            .and_then(Ui::take_window_command);
        let Some(command) = command else {
            return Ok(());
        };
        match command {
            WindowCommand::Drag => self.windows[index].window.drag(),
            WindowCommand::Resize(edge) => {
                self.windows[index].window.drag_resize(platform_edge(edge))
            }
            WindowCommand::Minimize => self.windows[index].window.set_minimized(true),
            WindowCommand::ToggleMaximize => {
                let maximized = self.windows[index].window.is_maximized();
                self.windows[index].window.set_maximized(!maximized);
            }
            WindowCommand::Close => {
                let id = self.windows[index].window.id();
                self.handle(cx, id, WindowEvent::CloseRequested)?;
                return Ok(());
            }
            WindowCommand::ShowMenu(x, y) => {
                self.windows[index]
                    .window
                    .show_window_menu(x as f32, y as f32);
            }
        }
        self.sync_chrome(index);
        self.windows[index].window.request_redraw();
        Ok(())
    }

    fn recover_device(&mut self) -> Result<()> {
        if self.recoveries >= 3 {
            return Err(Error::DeviceLost);
        }
        self.recoveries += 1;
        tracing::warn!("the GPU device was lost; rebuilding renderer resources");
        for open in &mut self.windows {
            open.target = None;
        }
        self.renderer = None;
        let Some(first) = self.windows.first() else {
            return Ok(());
        };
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
            let required =
                std::env::var("VIDE_REQUIRE_GPU").is_ok_and(|v| !v.is_empty() && v != "0");
            config.validation = if required {
                Validation::Required
            } else {
                Validation::IfAvailable
            };
        }
        let renderer = Renderer::new_for_window(&config, &first.window)?;
        self.log = Some(renderer.validation_log());
        for open in &mut self.windows {
            open.target = Some(renderer.create_window_target(&open.window)?);
            open.painted = None;
            open.window.request_redraw();
        }
        self.renderer = Some(renderer);
        Ok(())
    }

    fn fail(&mut self, cx: &EventContext<'_>, error: Error) {
        if error == Error::DeviceLost && self.recover_device().is_ok() {
            return;
        }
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
                test.initial = first
                    .target
                    .as_ref()
                    .map(WindowTarget::size)
                    .unwrap_or_default();
                let config = &self.app.windows[0].config;
                if let Some(size) = first
                    .window
                    .request_inner_size(config.width + 120, config.height + 80)
                {
                    if let Some(target) = first.target.as_mut() {
                        target.resize(size);
                    }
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

/// The shadow Vide draws itself, if this window and surface use one.
fn client_shadow(
    decorations: Decorations,
    transparent: bool,
    shadow: Option<WindowShadow>,
) -> Option<WindowShadow> {
    let framed = matches!(decorations, Decorations::Integrated | Decorations::Custom);
    let supported = vide_core::ChromeCapabilities::current().client_shadow;
    shadow.filter(|_| framed && supported && transparent)
}

fn platform_edge(edge: vide_core::ResizeEdge) -> vide_platform::ResizeEdge {
    match edge {
        vide_core::ResizeEdge::North => vide_platform::ResizeEdge::North,
        vide_core::ResizeEdge::South => vide_platform::ResizeEdge::South,
        vide_core::ResizeEdge::West => vide_platform::ResizeEdge::West,
        vide_core::ResizeEdge::East => vide_platform::ResizeEdge::East,
        vide_core::ResizeEdge::NorthWest => vide_platform::ResizeEdge::NorthWest,
        vide_core::ResizeEdge::NorthEast => vide_platform::ResizeEdge::NorthEast,
        vide_core::ResizeEdge::SouthWest => vide_platform::ResizeEdge::SouthWest,
        vide_core::ResizeEdge::SouthEast => vide_platform::ResizeEdge::SouthEast,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_shadow_needs_custom_chrome_and_transparency() {
        let shadow = Some(WindowShadow::default());
        let expected = shadow.filter(|_| vide_core::ChromeCapabilities::current().client_shadow);
        assert_eq!(client_shadow(Decorations::Custom, true, shadow), expected);
        assert_eq!(
            client_shadow(Decorations::Integrated, true, shadow),
            expected
        );
        assert_eq!(client_shadow(Decorations::Native, true, shadow), None);
        assert_eq!(client_shadow(Decorations::Custom, false, shadow), None);
        assert_eq!(client_shadow(Decorations::Custom, true, None), None);
    }
}
