//! Maps platform input onto the core's input events.

use vide_core::{Cursor, InputEvent, Key, Modifiers, PointerButton, ShortcutConvention};
use vide_platform::{CursorShape, KeyCode, MouseButtonKind, WindowEvent};
use vide_scene::Point;

pub(crate) fn convention() -> ShortcutConvention {
    if vide_platform::shortcuts_use_command() {
        ShortcutConvention::Command
    } else {
        ShortcutConvention::Control
    }
}

pub(crate) fn translate(event: WindowEvent) -> Option<InputEvent> {
    Some(match event {
        WindowEvent::PointerMoved { x, y } => InputEvent::PointerMoved(Point::new(x, y)),
        WindowEvent::PointerLeft => InputEvent::PointerLeft,
        WindowEvent::PointerButton { button, pressed } => {
            let b = match button {
                MouseButtonKind::Left => PointerButton::Primary,
                MouseButtonKind::Right => PointerButton::Secondary,
                MouseButtonKind::Middle => PointerButton::Middle,
            };
            if pressed {
                InputEvent::PointerDown(b)
            } else {
                InputEvent::PointerUp(b)
            }
        }
        WindowEvent::Wheel { dx, dy } => InputEvent::Wheel(Point::new(dx, dy)),
        WindowEvent::Modifiers(m) => InputEvent::ModifiersChanged(Modifiers {
            shift: m.shift,
            ctrl: m.ctrl,
            alt: m.alt,
            meta: m.meta,
        }),
        WindowEvent::Focused(f) => InputEvent::WindowFocus(f),
        WindowEvent::Text(text) => InputEvent::Text(vide_core::TextInputEvent {
            text,
            modifiers: vide_core::Modifiers::NONE,
        }),
        WindowEvent::ImePreedit { text, cursor } => InputEvent::Ime(vide_core::ImeEvent {
            preedit: text,
            cursor,
            commit: false,
        }),
        WindowEvent::ImeCommit(text) => InputEvent::Ime(vide_core::ImeEvent {
            preedit: text,
            cursor: None,
            commit: true,
        }),
        WindowEvent::ImeDisabled => InputEvent::Ime(vide_core::ImeEvent {
            preedit: String::new(),
            cursor: None,
            commit: false,
        }),
        WindowEvent::FilesDropped(paths) => InputEvent::FilesDropped(paths),
        WindowEvent::Key {
            key,
            pressed,
            repeat,
        } => {
            let key = match key {
                KeyCode::Char(c) => Key::from_char(c),
                KeyCode::Enter => Key::Enter,
                KeyCode::Space => Key::Space,
                KeyCode::Tab => Key::Tab,
                KeyCode::Escape => Key::Escape,
                KeyCode::Backspace => Key::Backspace,
                KeyCode::Delete => Key::Delete,
                KeyCode::Left => Key::Left,
                KeyCode::Right => Key::Right,
                KeyCode::Up => Key::Up,
                KeyCode::Down => Key::Down,
                KeyCode::Home => Key::Home,
                KeyCode::End => Key::End,
                KeyCode::PageUp => Key::PageUp,
                KeyCode::PageDown => Key::PageDown,
                KeyCode::F(n) => Key::F(n),
                _ => return None,
            };
            if pressed {
                InputEvent::KeyDown { key, repeat }
            } else {
                InputEvent::KeyUp(key)
            }
        }
        _ => return None,
    })
}

pub(crate) fn cursor(c: Cursor) -> CursorShape {
    match c {
        Cursor::Pointer => CursorShape::Pointer,
        Cursor::Text => CursorShape::Text,
        Cursor::Grab => CursorShape::Grab,
        Cursor::Crosshair => CursorShape::Crosshair,
        Cursor::ResizeHorizontal => CursorShape::ResizeHorizontal,
        Cursor::ResizeVertical => CursorShape::ResizeVertical,
        _ => CursorShape::Default,
    }
}
