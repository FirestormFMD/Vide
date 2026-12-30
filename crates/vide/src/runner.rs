use std::time::{Duration, Instant};

use vide_platform::{EventContext, EventHandler, Window, WindowEvent, WindowId};
use vide_scene::{DisplayList, PhysicalSize};
use vide_vulkan::{FrameStatus, Renderer, RendererConfig, Validation, ValidationLog, WindowTarget};

use crate::testing::LifecycleReport;
use crate::{App, Error, Result};

pub(crate) fn run(app: App, self_test: bool) -> Result<LifecycleReport> {
    app.validate()?;
    let mut runner = Runner {
        app,
        windows: Vec::new(),
        renderer: None,
        error: None,
        log: None,
        test: self_test.then(SelfTest::new),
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
}

struct Runner {
    app: App,
    windows: Vec<OpenWindow>,
    renderer: Option<Renderer>,
    error: Option<Error>,
    log: Option<ValidationLog>,
    test: Option<SelfTest>,
}

impl Runner {
    fn open_windows(&mut self, cx: &EventContext<'_>) -> Result<()> {
        for options in &self.app.windows {
            let window = cx.create_window(&options.config)?;
            let renderer = match &self.renderer {
                Some(renderer) => renderer,
                None => {
                    let mut config = RendererConfig {
                        app_name: self.app.name.clone(),
                        power_preference: self.app.power_preference,
                        validation: Validation::default(),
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
            window.request_redraw();
            self.windows.push(OpenWindow {
                target,
                window,
                list: DisplayList::new(options.background),
            });
        }
        Ok(())
    }

    fn draw(&mut self, index: usize) -> Result<()> {
        let open = &mut self.windows[index];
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
                // Draw now: some platforms hold back redraw events during a
                // live resize.
                self.draw(index)?;
            }
            WindowEvent::ScaleFactorChanged(_) => {
                let open = &mut self.windows[index];
                open.target.resize(open.window.inner_size());
                open.window.request_redraw();
            }
            WindowEvent::Occluded(false) => self.windows[index].window.request_redraw(),
            WindowEvent::RedrawRequested => self.draw(index)?,
            _ => {}
        }
        Ok(())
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
                }
                first.window.request_redraw();
            }
            Stage::Resizing if test.report.resized => {
                test.stage = Stage::Closing;
                let ids: Vec<_> = self.windows.iter().map(|w| w.window.id()).collect();
                for id in ids {
                    self.handle(cx, id, WindowEvent::CloseRequested)?;
                }
            }
            _ => {}
        }
        Ok(())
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
    Closing,
}

struct SelfTest {
    stage: Stage,
    seen: Vec<bool>,
    initial: PhysicalSize,
    deadline: Instant,
    report: LifecycleReport,
}

impl SelfTest {
    fn new() -> Self {
        Self {
            stage: Stage::Opening,
            seen: Vec::new(),
            initial: PhysicalSize::default(),
            deadline: Instant::now() + Duration::from_secs(30),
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
