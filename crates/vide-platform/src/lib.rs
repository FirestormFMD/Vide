//! Windows and the event loop for Vide.
//!
//! This crate wraps `winit` so that the rest of the workspace never names a
//! `winit` type. Implement [`EventHandler`] and pass it to [`run`].
//!
//! ```no_run
//! use vide_platform::{EventContext, EventHandler, Window, WindowConfig, WindowEvent};
//!
//! struct Demo(Option<Window>);
//!
//! impl EventHandler for Demo {
//!     fn start(&mut self, cx: &EventContext<'_>) {
//!         self.0 = Some(cx.create_window(&WindowConfig::new("Demo")).unwrap());
//!     }
//!
//!     fn window_event(&mut self, cx: &EventContext<'_>, _: vide_platform::WindowId, event: WindowEvent) {
//!         if event == WindowEvent::CloseRequested {
//!             cx.exit();
//!         }
//!     }
//! }
//!
//! vide_platform::run(&mut Demo(None)).unwrap();
//! ```

mod input;
mod os;

use std::collections::HashMap;

use std::fmt;
use std::sync::Arc;
use std::time::Instant;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use vide_scene::PhysicalSize;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle,
};

pub use input::{CursorShape, KeyCode, ModifierKeys, MouseButtonKind, shortcuts_use_command};

pub use os::{cache_dir, graphics_driver_hint, show_error_dialog, vulkan_loader_candidates};

/// Errors raised by the windowing layer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PlatformError {
    /// The event loop could not be created or stopped with an error.
    #[error("the event loop failed: {0}")]
    EventLoop(String),
    /// The operating system refused to create a window.
    #[error("could not create a window: {0}")]
    CreateWindow(String),
}

/// Settings used to create a [`Window`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowConfig {
    /// Text shown in the title bar.
    pub title: String,
    /// Initial inner width in logical pixels.
    pub width: u32,
    /// Initial inner height in logical pixels.
    pub height: u32,
    /// Optional minimum inner size in logical pixels.
    pub min_size: Option<(u32, u32)>,
    /// Whether the user can resize the window.
    pub resizable: bool,
}

impl WindowConfig {
    /// Creates a resizable 800 × 600 configuration with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 800,
            height: 600,
            min_size: None,
            resizable: true,
        }
    }
}

/// Identifies a [`Window`] within one event loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(winit::window::WindowId);

/// An event delivered to a window.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum WindowEvent {
    /// The user asked to close the window.
    CloseRequested,
    /// The inner size changed. A zero size means the window is minimized.
    Resized(PhysicalSize),
    /// The window moved to a display with a different scale factor.
    ScaleFactorChanged(f64),
    /// The window became hidden (`true`) or visible again (`false`).
    Occluded(bool),
    /// The window's contents need to be drawn.
    RedrawRequested,
    /// The window gained or lost keyboard focus.
    Focused(bool),
    /// The pointer moved to a position in logical pixels.
    PointerMoved {
        /// Distance from the left edge.
        x: f32,
        /// Distance from the top edge.
        y: f32,
    },
    /// The pointer left the window.
    PointerLeft,
    /// A mouse button changed state.
    PointerButton {
        /// The button.
        button: MouseButtonKind,
        /// `true` when pressed.
        pressed: bool,
    },
    /// Scrolling in logical pixels. Positive `dy` moves down the content.
    Wheel {
        /// Horizontal distance.
        dx: f32,
        /// Vertical distance.
        dy: f32,
    },
    /// A key changed state.
    Key {
        /// The key.
        key: KeyCode,
        /// `true` when pressed.
        pressed: bool,
        /// Whether this is an auto-repeat.
        repeat: bool,
    },
    /// The held modifier keys changed.
    Modifiers(ModifierKeys),
}

/// Wakes a sleeping event loop from any thread.
#[derive(Clone, Debug)]
pub struct Waker(EventLoopProxy<()>);

impl Waker {
    /// Wakes the loop so that [`EventHandler::about_to_wait`] runs soon.
    pub fn wake(&self) {
        // Fails only once the loop has ended, when there is nothing to wake.
        let _ = self.0.send_event(());
    }
}

/// A connection to the display server, kept alive while held.
#[derive(Clone, Debug)]
pub struct Display(OwnedDisplayHandle);

impl HasDisplayHandle for Display {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

/// A shared handle to a native window.
///
/// The native window stays alive until the last clone is dropped, which lets
/// a renderer keep it alive for as long as its surface exists.
#[derive(Clone, Debug)]
pub struct Window(Arc<winit::window::Window>);

impl Window {
    /// Returns this window's identifier.
    pub fn id(&self) -> WindowId {
        WindowId(self.0.id())
    }

    /// Returns the inner size in physical pixels.
    pub fn inner_size(&self) -> PhysicalSize {
        to_size(self.0.inner_size())
    }

    /// Returns the number of physical pixels per logical pixel.
    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    /// Schedules a [`WindowEvent::RedrawRequested`] event.
    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    /// Asks for a new inner size in logical pixels.
    ///
    /// Returns the new physical size when it applied immediately. Otherwise a
    /// [`WindowEvent::Resized`] event follows.
    pub fn request_inner_size(&self, width: u32, height: u32) -> Option<PhysicalSize> {
        self.0
            .request_inner_size(LogicalSize::new(width, height))
            .map(to_size)
    }

    /// Sets the pointer shape shown over the window.
    pub fn set_cursor(&self, shape: CursorShape) {
        self.0.set_cursor(shape.icon());
    }

    /// Minimizes or restores the window.
    ///
    /// Wayland compositors do not let applications restore a window.
    pub fn set_minimized(&self, minimized: bool) {
        self.0.set_minimized(minimized);
    }

    /// Tells the window system that a frame is about to be presented.
    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

fn to_size(size: winit::dpi::PhysicalSize<u32>) -> PhysicalSize {
    PhysicalSize::new(size.width, size.height)
}

/// Access to the running event loop from inside an [`EventHandler`].
pub struct EventContext<'a> {
    event_loop: &'a ActiveEventLoop,
    proxy: &'a EventLoopProxy<()>,
    scales: &'a std::cell::RefCell<HashMap<winit::window::WindowId, f64>>,
}

impl fmt::Debug for EventContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventContext").finish_non_exhaustive()
    }
}

impl EventContext<'_> {
    /// Returns a handle to the display connection.
    pub fn display(&self) -> Display {
        Display(self.event_loop.owned_display_handle())
    }

    /// Opens a new window.
    ///
    /// # Errors
    ///
    /// Returns [`PlatformError::CreateWindow`] if the OS refuses.
    pub fn create_window(&self, config: &WindowConfig) -> Result<Window, PlatformError> {
        let mut attributes = winit::window::Window::default_attributes()
            .with_title(config.title.clone())
            .with_inner_size(LogicalSize::new(config.width, config.height))
            .with_resizable(config.resizable);
        if let Some((width, height)) = config.min_size {
            attributes = attributes.with_min_inner_size(LogicalSize::new(width, height));
        }
        self.event_loop
            .create_window(attributes)
            .map(|window| {
                self.scales
                    .borrow_mut()
                    .insert(window.id(), window.scale_factor());
                Window(Arc::new(window))
            })
            .map_err(|e| PlatformError::CreateWindow(e.to_string()))
    }

    /// Returns a handle that wakes the loop from other threads.
    pub fn waker(&self) -> Waker {
        Waker(self.proxy.clone())
    }

    /// Asks the event loop to stop. [`EventHandler::exit`] runs next.
    pub fn exit(&self) {
        self.event_loop.exit();
    }

    /// Returns `true` once [`exit`](Self::exit) has been called.
    pub fn is_exiting(&self) -> bool {
        self.event_loop.exiting()
    }

    /// Wakes the loop at `deadline`, or sleeps until the next event if `None`.
    pub fn wake_at(&self, deadline: Option<Instant>) {
        self.event_loop
            .set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

/// Receives callbacks from the event loop.
pub trait EventHandler {
    /// Called once when the event loop is ready for windows.
    fn start(&mut self, cx: &EventContext<'_>);

    /// Called for each event on a window.
    fn window_event(&mut self, cx: &EventContext<'_>, window: WindowId, event: WindowEvent);

    /// Called after a batch of events, before the loop goes to sleep.
    fn about_to_wait(&mut self, _cx: &EventContext<'_>) {}

    /// Called once before the event loop ends.
    ///
    /// Release windows and GPU resources here. On macOS the process may end
    /// without returning from [`run`].
    fn exit(&mut self) {}
}

/// Runs the event loop until [`EventContext::exit`] is called.
///
/// The loop sleeps whenever there are no events. Call this from the main
/// thread, at most once per process.
///
/// # Errors
///
/// Returns [`PlatformError::EventLoop`] when no display is available, when
/// called off the main thread or a second time, or when the loop fails.
pub fn run(handler: &mut dyn EventHandler) -> Result<(), PlatformError> {
    let event_loop = EventLoop::<()>::with_user_event()
        .build()
        .map_err(|e| PlatformError::EventLoop(e.to_string()))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut adapter = Adapter {
        handler,
        started: false,
        proxy: event_loop.create_proxy(),
        scales: Default::default(),
    };
    event_loop
        .run_app(&mut adapter)
        .map_err(|e| PlatformError::EventLoop(e.to_string()))
}

struct Adapter<'a> {
    handler: &'a mut dyn EventHandler,
    started: bool,
    proxy: EventLoopProxy<()>,
    scales: std::cell::RefCell<HashMap<winit::window::WindowId, f64>>,
}

macro_rules! context {
    ($self:ident, $event_loop:ident) => {
        &EventContext {
            event_loop: $event_loop,
            proxy: &$self.proxy,
            scales: &$self.scales,
        }
    };
}

impl ApplicationHandler for Adapter<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.started {
            self.started = true;
            self.handler.start(context!(self, event_loop));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        use winit::event::WindowEvent as W;
        if event_loop.exiting() {
            return;
        }
        let event = match event {
            W::CloseRequested => WindowEvent::CloseRequested,
            W::Resized(size) => WindowEvent::Resized(to_size(size)),
            W::ScaleFactorChanged { scale_factor, .. } => {
                self.scales.borrow_mut().insert(window_id, scale_factor);
                WindowEvent::ScaleFactorChanged(scale_factor)
            }
            W::Occluded(occluded) => WindowEvent::Occluded(occluded),
            W::RedrawRequested => WindowEvent::RedrawRequested,
            other => {
                let scale = self.scales.borrow().get(&window_id).copied().unwrap_or(1.0);
                match input::translate(other, scale) {
                    Some(e) => e,
                    None => return,
                }
            }
        };
        tracing::trace!(?event, "window event");
        self.handler
            .window_event(context!(self, event_loop), WindowId(window_id), event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if !event_loop.exiting() {
            self.handler.about_to_wait(context!(self, event_loop));
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.handler.exit();
    }
}
