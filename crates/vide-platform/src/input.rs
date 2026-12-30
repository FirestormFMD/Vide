//! Translation of `winit` input into platform-neutral events.

use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent as W};
use winit::keyboard::{Key as WKey, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

use crate::WindowEvent;

/// Logical pixels scrolled per wheel line.
const LINE: f32 = 40.0;

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButtonKind {
    /// Left button.
    Left,
    /// Right button.
    Right,
    /// Middle button.
    Middle,
}

/// Modifier keys held down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierKeys {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt or Option.
    pub alt: bool,
    /// Command, Windows or Super.
    pub meta: bool,
}

/// A keyboard key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum KeyCode {
    Char(char),
    Enter,
    Space,
    Tab,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
}

/// A pointer shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum CursorShape {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Crosshair,
    ResizeHorizontal,
    ResizeVertical,
}

impl CursorShape {
    pub(crate) fn icon(self) -> winit::window::CursorIcon {
        use winit::window::CursorIcon as C;
        match self {
            Self::Default => C::Default,
            Self::Pointer => C::Pointer,
            Self::Text => C::Text,
            Self::Grab => C::Grab,
            Self::Crosshair => C::Crosshair,
            Self::ResizeHorizontal => C::EwResize,
            Self::ResizeVertical => C::NsResize,
        }
    }
}

/// Returns `true` where shortcuts use Command instead of Control.
pub fn shortcuts_use_command() -> bool {
    cfg!(target_os = "macos")
}

fn key(k: &WKey) -> Option<KeyCode> {
    use NamedKey as N;
    Some(match k {
        WKey::Character(s) => match s.chars().next()? {
            ' ' => KeyCode::Space,
            c if c.is_control() => return None,
            c => KeyCode::Char(c.to_lowercase().next().unwrap_or(c)),
        },
        WKey::Named(n) => match n {
            N::Enter => KeyCode::Enter,
            N::Space => KeyCode::Space,
            N::Tab => KeyCode::Tab,
            N::Escape => KeyCode::Escape,
            N::Backspace => KeyCode::Backspace,
            N::Delete => KeyCode::Delete,
            N::ArrowLeft => KeyCode::Left,
            N::ArrowRight => KeyCode::Right,
            N::ArrowUp => KeyCode::Up,
            N::ArrowDown => KeyCode::Down,
            N::Home => KeyCode::Home,
            N::End => KeyCode::End,
            N::PageUp => KeyCode::PageUp,
            N::PageDown => KeyCode::PageDown,
            N::F1 => KeyCode::F(1),
            N::F2 => KeyCode::F(2),
            N::F3 => KeyCode::F(3),
            N::F4 => KeyCode::F(4),
            N::F5 => KeyCode::F(5),
            N::F6 => KeyCode::F(6),
            N::F7 => KeyCode::F(7),
            N::F8 => KeyCode::F(8),
            N::F9 => KeyCode::F(9),
            N::F10 => KeyCode::F(10),
            N::F11 => KeyCode::F(11),
            N::F12 => KeyCode::F(12),
            _ => return None,
        },
        _ => return None,
    })
}

/// Falls back to the physical key for non-Latin layouts, so shortcuts work.
fn physical(k: winit::keyboard::PhysicalKey) -> Option<KeyCode> {
    let winit::keyboard::PhysicalKey::Code(code) = k else {
        return None;
    };
    let name = format!("{code:?}");
    let rest = name
        .strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))?;
    let mut chars = rest.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(KeyCode::Char(c.to_ascii_lowercase())),
        _ => None,
    }
}

pub(crate) fn translate(event: W, scale: f64) -> Option<WindowEvent> {
    Some(match event {
        W::CursorMoved { position, .. } => WindowEvent::PointerMoved {
            x: (position.x / scale) as f32,
            y: (position.y / scale) as f32,
        },
        W::CursorLeft { .. } => WindowEvent::PointerLeft,
        W::MouseInput { state, button, .. } => WindowEvent::PointerButton {
            button: match button {
                MouseButton::Left => MouseButtonKind::Left,
                MouseButton::Right => MouseButtonKind::Right,
                MouseButton::Middle => MouseButtonKind::Middle,
                _ => return None,
            },
            pressed: state == ElementState::Pressed,
        },
        W::MouseWheel { delta, .. } => {
            let (dx, dy) = match delta {
                MouseScrollDelta::LineDelta(x, y) => (-x * LINE, -y * LINE),
                MouseScrollDelta::PixelDelta(p) => ((-p.x / scale) as f32, (-p.y / scale) as f32),
            };
            WindowEvent::Wheel { dx, dy }
        }
        W::ModifiersChanged(m) => {
            let s = m.state();
            WindowEvent::Modifiers(ModifierKeys {
                shift: s.shift_key(),
                ctrl: s.control_key(),
                alt: s.alt_key(),
                meta: s.super_key(),
            })
        }
        W::Focused(f) => WindowEvent::Focused(f),
        W::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } => {
            let mut code = key(&event.key_without_modifiers()).or_else(|| key(&event.logical_key));
            if matches!(code, Some(KeyCode::Char(c)) if !c.is_ascii())
                && let Some(p) = physical(event.physical_key)
            {
                code = Some(p);
            }
            WindowEvent::Key {
                key: code?,
                pressed: event.state == ElementState::Pressed,
                repeat: event.repeat,
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_keys() {
        assert_eq!(key(&WKey::Character("A".into())), Some(KeyCode::Char('a')));
        assert_eq!(key(&WKey::Named(NamedKey::F5)), Some(KeyCode::F(5)));
        assert_eq!(key(&WKey::Named(NamedKey::Shift)), None);
        let code = winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::KeyS);
        assert_eq!(physical(code), Some(KeyCode::Char('s')));
    }
}
