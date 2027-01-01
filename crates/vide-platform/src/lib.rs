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
//!         let window = cx.create_window(&WindowConfig::new("Demo")).unwrap();
//!         window.set_visible(true);
//!         self.0 = Some(window);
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

mod access;
mod chrome;
mod clipboard;
mod dialog;
mod input;
mod menu;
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

pub use access::{AccessItem, AccessRole, AccessUpdate};
pub use chrome::{Decorations, ResizeEdge, SafeInsets};
pub use clipboard::SystemClipboard;
pub use dialog::{FileFilter, pick_folder, pick_open_file, pick_save_file};
pub use input::{CursorShape, KeyCode, ModifierKeys, MouseButtonKind, shortcuts_use_command};
pub use menu::install_app_menu;
pub use os::{
    cache_dir, graphics_driver_hint, reduced_motion, show_error_dialog, vulkan_loader_candidates,
};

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
    /// Title bar and border mode.
    pub decorations: Decorations,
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
            decorations: Decorations::Native,
        }
    }
}

/// Identifies a [`Window`] within one event loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(winit::window::WindowId);

/// The operating system's preferred color scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorScheme {
    /// Light surfaces.
    Light,
    /// Dark surfaces.
    Dark,
}

/// A request from a screen reader.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessRequest {
    /// The platform asked for the initial accessibility tree.
    Initialize,
    /// Move focus to the node.
    Focus(u64),
    /// Activate the node.
    Click(u64),
}

/// An event delivered to a window.
#[derive(Clone, Debug, PartialEq)]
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
    /// Text produced by the keyboard layout.
    Text(String),
    /// IME composition started or the preedit changed.
    ImePreedit {
        /// Current preedit text.
        text: String,
        /// Caret range inside the preedit, in bytes.
        cursor: Option<(usize, usize)>,
    },
    /// IME composition committed this text.
    ImeCommit(String),
    /// IME composition ended without a separate commit.
    ImeDisabled,
    /// The system light or dark preference changed.
    ThemeChanged(ColorScheme),
    /// A screen reader asked for a tree or an action.
    Accessibility(AccessRequest),
    /// The user dropped files onto the window.
    FilesDropped(Vec<std::path::PathBuf>),
}

/// Wakes a sleeping event loop from any thread.
#[derive(Clone, Debug)]
pub struct Waker(EventLoopProxy<UserEvent>);

impl Waker {
    /// Wakes the loop so that [`EventHandler::about_to_wait`] runs soon.
    pub fn wake(&self) {
        // Fails only once the loop has ended, when there is nothing to wake.
        let _ = self.0.send_event(UserEvent::Wake);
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
#[derive(Clone)]
pub struct Window {
    inner: Arc<winit::window::Window>,
    access: std::rc::Rc<std::cell::RefCell<Option<accesskit_winit::Adapter>>>,
    ime_active: std::rc::Rc<std::cell::Cell<bool>>,
    modifiers: std::rc::Rc<std::cell::Cell<ModifierKeys>>,
    decorations: Decorations,
    transparent: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Window {
    /// Decoration mode this window was created with.
    pub fn decorations(&self) -> Decorations {
        self.decorations
    }
}

impl fmt::Debug for Window {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Window")
            .field("id", &self.id())
            .finish_non_exhaustive()
    }
}

impl Window {
    /// Returns this window's identifier.
    pub fn id(&self) -> WindowId {
        WindowId(self.inner.id())
    }

    /// Returns the inner size in physical pixels.
    pub fn inner_size(&self) -> PhysicalSize {
        to_size(self.inner.inner_size())
    }

    /// Returns the number of physical pixels per logical pixel.
    pub fn scale_factor(&self) -> f64 {
        self.inner.scale_factor()
    }

    /// Schedules a [`WindowEvent::RedrawRequested`] event.
    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }

    /// Shows or hides the native window.
    pub fn set_visible(&self, visible: bool) {
        self.inner.set_visible(visible);
    }

    /// Asks for a new inner size in logical pixels.
    ///
    /// Returns the new physical size when it applied immediately. Otherwise a
    /// [`WindowEvent::Resized`] event follows.
    pub fn request_inner_size(&self, width: u32, height: u32) -> Option<PhysicalSize> {
        self.inner
            .request_inner_size(LogicalSize::new(width, height))
            .map(to_size)
    }

    /// Sets the pointer shape shown over the window.
    pub fn set_cursor(&self, shape: CursorShape) {
        self.inner.set_cursor(shape.icon());
    }

    /// Minimizes or restores the window.
    ///
    /// Wayland compositors do not let applications restore a window.
    pub fn set_minimized(&self, minimized: bool) {
        self.inner.set_minimized(minimized);
    }

    /// Tells the window system that a frame is about to be presented.
    pub fn pre_present_notify(&self) {
        self.inner.pre_present_notify();
    }

    /// Enables or disables input-method composition for this window.
    pub fn set_ime_allowed(&self, allowed: bool) {
        self.inner.set_ime_allowed(allowed);
    }

    /// Places the IME candidate window near `area`, in logical pixels.
    pub fn set_ime_cursor_area(&self, area: vide_scene::Rect) {
        self.inner.set_ime_cursor_area(
            winit::dpi::LogicalPosition::new(f64::from(area.x), f64::from(area.y)),
            winit::dpi::LogicalSize::new(
                f64::from(area.width.max(1.0)),
                f64::from(area.height.max(1.0)),
            ),
        );
    }

    /// Returns the system color scheme, when the platform reports one.
    pub fn theme(&self) -> Option<ColorScheme> {
        self.inner.theme().map(|theme| match theme {
            winit::window::Theme::Light => ColorScheme::Light,
            winit::window::Theme::Dark => ColorScheme::Dark,
        })
    }

    /// Publishes an accessibility update when a screen reader is listening.
    pub fn update_accessibility(&self, update: &AccessUpdate) {
        if let Some(adapter) = self.access.borrow_mut().as_mut() {
            adapter.update_if_active(|| access::to_tree_update(update));
        }
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}

#[derive(Debug)]
enum UserEvent {
    Wake,
    Access(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Access(event)
    }
}

fn to_size(size: winit::dpi::PhysicalSize<u32>) -> PhysicalSize {
    PhysicalSize::new(size.width, size.height)
}

/// Access to the running event loop from inside an [`EventHandler`].
pub struct EventContext<'a> {
    event_loop: &'a ActiveEventLoop,
    proxy: &'a EventLoopProxy<UserEvent>,
    scales: &'a std::cell::RefCell<HashMap<winit::window::WindowId, f64>>,
    windows: &'a std::cell::RefCell<HashMap<winit::window::WindowId, Window>>,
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
            .with_resizable(config.resizable)
            .with_enabled_buttons(if config.resizable {
                winit::window::WindowButtons::all()
            } else {
                winit::window::WindowButtons::CLOSE | winit::window::WindowButtons::MINIMIZE
            })
            .with_visible(false);
        attributes = chrome::apply_attributes(attributes, config.decorations);
        let transparent = attributes.transparent;
        if let Some((width, height)) = config.min_size {
            attributes = attributes.with_min_inner_size(LogicalSize::new(width, height));
        }
        self.event_loop
            .create_window(attributes)
            .map(|window| {
                self.scales
                    .borrow_mut()
                    .insert(window.id(), window.scale_factor());
                let adapter = accesskit_winit::Adapter::with_event_loop_proxy(
                    self.event_loop,
                    &window,
                    self.proxy.clone(),
                );
                let handle = Window {
                    inner: Arc::new(window),
                    access: std::rc::Rc::new(std::cell::RefCell::new(Some(adapter))),
                    ime_active: std::rc::Rc::new(std::cell::Cell::new(false)),
                    modifiers: std::rc::Rc::new(std::cell::Cell::new(ModifierKeys::default())),
                    decorations: config.decorations,
                    transparent: std::rc::Rc::new(std::cell::Cell::new(transparent)),
                };
                if config.decorations != Decorations::Native {
                    chrome::after_create(&handle);
                }
                self.windows
                    .borrow_mut()
                    .insert(handle.inner.id(), handle.clone());
                handle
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
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| PlatformError::EventLoop(e.to_string()))?;
    install_app_menu();
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut adapter = Adapter {
        handler,
        started: false,
        proxy: event_loop.create_proxy(),
        scales: Default::default(),
        windows: Default::default(),
    };
    event_loop
        .run_app(&mut adapter)
        .map_err(|e| PlatformError::EventLoop(e.to_string()))
}

struct Adapter<'a> {
    handler: &'a mut dyn EventHandler,
    started: bool,
    proxy: EventLoopProxy<UserEvent>,
    scales: std::cell::RefCell<HashMap<winit::window::WindowId, f64>>,
    windows: std::cell::RefCell<HashMap<winit::window::WindowId, Window>>,
}

macro_rules! context {
    ($self:ident, $event_loop:ident) => {
        &EventContext {
            event_loop: $event_loop,
            proxy: &$self.proxy,
            scales: &$self.scales,
            windows: &$self.windows,
        }
    };
}

impl ApplicationHandler<UserEvent> for Adapter<'_> {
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
        if let Some(window) = self.windows.borrow().get(&window_id)
            && let Some(adapter) = window.access.borrow_mut().as_mut()
        {
            adapter.process_event(&window.inner, &event);
        }
        let events = match event {
            W::CloseRequested => vec![WindowEvent::CloseRequested],
            W::Resized(size) => vec![WindowEvent::Resized(to_size(size))],
            W::ScaleFactorChanged { scale_factor, .. } => {
                self.scales.borrow_mut().insert(window_id, scale_factor);
                vec![WindowEvent::ScaleFactorChanged(scale_factor)]
            }
            W::Occluded(occluded) => vec![WindowEvent::Occluded(occluded)],
            W::DroppedFile(path) => vec![WindowEvent::FilesDropped(vec![path])],
            W::RedrawRequested => vec![WindowEvent::RedrawRequested],
            W::ThemeChanged(theme) => vec![WindowEvent::ThemeChanged(match theme {
                winit::window::Theme::Light => ColorScheme::Light,
                winit::window::Theme::Dark => ColorScheme::Dark,
            })],
            W::Ime(winit::event::Ime::Enabled) => {
                if let Some(window) = self.windows.borrow().get(&window_id) {
                    window.ime_active.set(true);
                }
                Vec::new()
            }
            W::Ime(winit::event::Ime::Disabled) => {
                if let Some(window) = self.windows.borrow().get(&window_id) {
                    window.ime_active.set(false);
                }
                vec![WindowEvent::ImeDisabled]
            }
            other => {
                let scale = self.scales.borrow().get(&window_id).copied().unwrap_or(1.0);
                let (ime_active, modifiers) = self
                    .windows
                    .borrow()
                    .get(&window_id)
                    .map(|w| (w.ime_active.get(), w.modifiers.get()))
                    .unwrap_or((false, ModifierKeys::default()));
                let events = input::translate_all(other, scale, ime_active, modifiers);
                if let Some(WindowEvent::Modifiers(m)) = events
                    .iter()
                    .find(|e| matches!(e, WindowEvent::Modifiers(_)))
                    && let Some(window) = self.windows.borrow().get(&window_id)
                {
                    window.modifiers.set(*m);
                }
                events
            }
        };
        if events.contains(&WindowEvent::CloseRequested) {
            self.windows.borrow_mut().remove(&window_id);
        }
        for event in events {
            tracing::trace!(?event, "window event");
            self.handler
                .window_event(context!(self, event_loop), WindowId(window_id), event);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let UserEvent::Access(event) = event else {
            return;
        };
        let request = match event.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => AccessRequest::Initialize,
            accesskit_winit::WindowEvent::AccessibilityDeactivated => return,
            accesskit_winit::WindowEvent::ActionRequested(action) => {
                let id = action.target_node.0;
                match action.action {
                    accesskit::Action::Focus => AccessRequest::Focus(id),
                    accesskit::Action::Click => AccessRequest::Click(id),
                    _ => return,
                }
            }
        };
        self.handler.window_event(
            context!(self, event_loop),
            WindowId(event.window_id),
            WindowEvent::Accessibility(request),
        );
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
