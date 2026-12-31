//! Native window operations for custom chrome.

use crate::Window;

#[cfg(windows)]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// How a window draws its title bar and border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Decorations {
    /// The operating system draws the title bar and border.
    #[default]
    Native,
    /// Content extends into the title bar.
    Integrated,
    /// The application draws the title bar, controls and border.
    Custom,
}

/// An edge or corner used to resize a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResizeEdge {
    /// Top edge.
    North,
    /// Bottom edge.
    South,
    /// Left edge.
    West,
    /// Right edge.
    East,
    /// Top-left corner.
    NorthWest,
    /// Top-right corner.
    NorthEast,
    /// Bottom-left corner.
    SouthWest,
    /// Bottom-right corner.
    SouthEast,
}

impl ResizeEdge {
    pub(crate) fn direction(self) -> winit::window::ResizeDirection {
        use winit::window::ResizeDirection as D;
        match self {
            Self::North => D::North,
            Self::South => D::South,
            Self::West => D::West,
            Self::East => D::East,
            Self::NorthWest => D::NorthWest,
            Self::NorthEast => D::NorthEast,
            Self::SouthWest => D::SouthWest,
            Self::SouthEast => D::SouthEast,
        }
    }
}

/// Space reserved for system window buttons, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeInsets {
    /// Top inset.
    pub top: f32,
    /// Right inset.
    pub right: f32,
    /// Bottom inset.
    pub bottom: f32,
    /// Left inset.
    pub left: f32,
}

impl Window {
    /// Starts an interactive window move. Call this from a drag region.
    pub fn drag(&self) {
        let _ = self.inner.drag_window();
    }

    /// Starts an interactive resize from `edge`.
    pub fn drag_resize(&self, edge: ResizeEdge) {
        let _ = self.inner.drag_resize_window(edge.direction());
    }

    /// Maximizes or restores the window.
    pub fn set_maximized(&self, maximized: bool) {
        self.inner.set_maximized(maximized);
    }

    /// Returns `true` when the window is maximized.
    pub fn is_maximized(&self) -> bool {
        self.inner.is_maximized()
    }

    /// Returns `true` when the window is fullscreen.
    pub fn is_fullscreen(&self) -> bool {
        self.inner.fullscreen().is_some()
    }

    /// Returns `true` when the window has keyboard focus.
    pub fn has_focus(&self) -> bool {
        self.inner.has_focus()
    }

    /// Returns `true` when the window was created with a transparent surface.
    pub fn is_transparent(&self) -> bool {
        self.transparent.get()
    }

    /// Shows the system window menu at a position in logical pixels.
    pub fn show_window_menu(&self, x: f32, y: f32) {
        self.inner
            .show_window_menu(winit::dpi::LogicalPosition::new(f64::from(x), f64::from(y)));
    }

    /// Space that content should leave for system buttons.
    pub fn safe_insets(&self) -> SafeInsets {
        safe_insets(self)
    }

    /// Tells the platform where the maximize button is, for snap layouts.
    pub fn set_maximize_button(&self, rect: Option<(f32, f32, f32, f32)>) {
        let scale = self.scale_factor() as f32;
        let rect = rect.map(|(x, y, w, h)| (x * scale, y * scale, w * scale, h * scale));
        set_maximize_button(self, rect);
    }
}

pub(crate) fn apply_attributes(
    attributes: winit::window::WindowAttributes,
    decorations: Decorations,
) -> winit::window::WindowAttributes {
    match decorations {
        Decorations::Native => attributes,
        Decorations::Integrated => integrated(attributes),
        Decorations::Custom => custom(attributes),
    }
}

#[cfg(target_os = "macos")]
fn integrated(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_titlebar_buttons_hidden(false)
}

#[cfg(not(target_os = "macos"))]
fn integrated(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    custom(attributes)
}

#[cfg(target_os = "macos")]
fn custom(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_titlebar_buttons_hidden(true)
        .with_decorations(true)
}

#[cfg(windows)]
fn custom(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    // Keep the native frame style so Aero Snap, resizing and the system menu
    // still work. The subclass removes the caption in `WM_NCCALCSIZE`.
    attributes.with_decorations(true)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn custom(attributes: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    attributes.with_decorations(false).with_transparent(true)
}

pub(crate) fn after_create(window: &Window) {
    after_create_os(window);
}

#[cfg(windows)]
fn after_create_os(window: &Window) {
    windows_chrome::install(window);
}

#[cfg(not(windows))]
fn after_create_os(_window: &Window) {}

#[cfg(target_os = "macos")]
fn safe_insets(window: &Window) -> SafeInsets {
    if window.decorations == Decorations::Integrated {
        SafeInsets {
            left: 72.0,
            ..SafeInsets::default()
        }
    } else {
        SafeInsets::default()
    }
}

#[cfg(not(target_os = "macos"))]
fn safe_insets(_window: &Window) -> SafeInsets {
    SafeInsets::default()
}

#[cfg(windows)]
fn set_maximize_button(window: &Window, rect: Option<(f32, f32, f32, f32)>) {
    windows_chrome::set_maximize_button(window, rect);
}

#[cfg(not(windows))]
fn set_maximize_button(_window: &Window, _rect: Option<(f32, f32, f32, f32)>) {}

#[cfg(windows)]
pub(crate) fn hwnd(window: &Window) -> Option<isize> {
    let handle = window.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
mod windows_chrome {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::Controls::MARGINS;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetClientRect, GetWindowLongPtrW, HTBOTTOM,
        HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTMAXBUTTON, HTRIGHT, HTTOP,
        HTTOPLEFT, HTTOPRIGHT, IsZoomed, NCCALCSIZE_PARAMS, SWP_FRAMECHANGED, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_NCCALCSIZE, WM_NCHITTEST,
        WNDPROC,
    };

    use super::{Window, hwnd};

    type WindowProc = isize;
    type ButtonRect = (f32, f32, f32, f32);

    static OLD_PROCS: Mutex<Option<HashMap<isize, WindowProc>>> = Mutex::new(None);
    static MAX_BUTTONS: Mutex<Option<HashMap<isize, ButtonRect>>> = Mutex::new(None);

    pub(super) fn install(window: &Window) {
        let Some(raw) = hwnd(window) else { return };
        let hwnd = raw as HWND;
        // SAFETY: `hwnd` comes from the live winit window. The previous
        // procedure is stored and restored only by process exit, which is
        // fine because the window is destroyed with the process or earlier
        // by winit after we stop receiving messages.
        unsafe {
            let old = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
            if old != 0 {
                OLD_PROCS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get_or_insert_with(HashMap::new)
                    .insert(raw, old);
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook as *const () as isize);
            }
            let margins = MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            let preference = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&preference as *const i32).cast(),
                std::mem::size_of_val(&preference) as u32,
            );
            let _ = SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }

    pub(super) fn set_maximize_button(window: &Window, rect: Option<(f32, f32, f32, f32)>) {
        let Some(raw) = hwnd(window) else { return };
        let mut map = MAX_BUTTONS.lock().unwrap_or_else(|e| e.into_inner());
        let map = map.get_or_insert_with(HashMap::new);
        match rect {
            Some(rect) => {
                map.insert(raw, rect);
            }
            None => {
                map.remove(&raw);
            }
        }
    }

    unsafe extern "system" fn hook(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCALCSIZE && wparam != 0 {
            // SAFETY: lparam points at NCCALCSIZE_PARAMS for this message.
            let params = unsafe { &mut *(lparam as *mut NCCALCSIZE_PARAMS) };
            // SAFETY: `hwnd` is the window receiving `WM_NCCALCSIZE`.
            if unsafe { IsZoomed(hwnd) } != 0 {
                let frame = 8;
                params.rgrc[0].left += frame;
                params.rgrc[0].top += frame;
                params.rgrc[0].right -= frame;
                params.rgrc[0].bottom -= frame;
            }
            return 0;
        }
        if msg == WM_NCHITTEST {
            let hit = hit_test(hwnd, lparam);
            if hit != HTCLIENT {
                return hit as LRESULT;
            }
        }
        let old = OLD_PROCS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|map| map.get(&(hwnd as isize)).copied());
        if let Some(old) = old {
            // SAFETY: `old` was returned by `GetWindowLongPtrW` for this window.
            let proc: WNDPROC = unsafe { std::mem::transmute(old) };
            // SAFETY: `old` is the window procedure winit installed.
            unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
        } else {
            // SAFETY: fallback to the default procedure.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }

    fn hit_test(hwnd: HWND, lparam: LPARAM) -> u32 {
        let mut point = POINT {
            x: (lparam as i32) & 0xFFFF,
            y: ((lparam as i32) >> 16) & 0xFFFF,
        };
        // Sign-extend the packed screen coordinates.
        point.x = point.x as i16 as i32;
        point.y = point.y as i16 as i32;
        // SAFETY: hwnd is the window receiving the hit test.
        unsafe {
            ScreenToClient(hwnd, &mut point);
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: rect is a live out-parameter.
        unsafe {
            GetClientRect(hwnd, &mut rect);
        }
        let border = 8;
        let left = point.x < rect.left + border;
        let right = point.x >= rect.right - border;
        let top = point.y < rect.top + border;
        let bottom = point.y >= rect.bottom - border;
        // SAFETY: `hwnd` is the window receiving the hit test.
        let zoomed = unsafe { IsZoomed(hwnd) } != 0;
        if !zoomed {
            let edge = match (left, right, top, bottom) {
                (true, _, true, _) => Some(HTTOPLEFT),
                (_, true, true, _) => Some(HTTOPRIGHT),
                (true, _, _, true) => Some(HTBOTTOMLEFT),
                (_, true, _, true) => Some(HTBOTTOMRIGHT),
                (true, _, _, _) => Some(HTLEFT),
                (_, true, _, _) => Some(HTRIGHT),
                (_, _, true, _) => Some(HTTOP),
                (_, _, _, true) => Some(HTBOTTOM),
                _ => None,
            };
            if let Some(edge) = edge {
                return edge;
            }
        }
        if let Some(button) = MAX_BUTTONS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|map| map.get(&(hwnd as isize)).copied())
        {
            let scale = 1.0; // logical pixels are converted by the runner later
            let _ = scale;
            if point.x as f32 >= button.0
                && point.x as f32 <= button.0 + button.2
                && point.y as f32 >= button.1
                && point.y as f32 <= button.1 + button.3
            {
                return HTMAXBUTTON;
            }
        }
        let _ = HTCAPTION;
        HTCLIENT
    }
}
