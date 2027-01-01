//! Input events and keyboard shortcuts.

use std::fmt;
use std::str::FromStr;

use vide_scene::Point;

/// A mouse or touchpad button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PointerButton {
    /// Usually the left button.
    #[default]
    Primary,
    /// Usually the right button.
    Secondary,
    /// Usually the wheel button.
    Middle,
}

/// Modifier keys held during an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt, or Option on macOS.
    pub alt: bool,
    /// Command on macOS, the Windows or Super key elsewhere.
    pub meta: bool,
}

impl Modifiers {
    /// No modifiers.
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };

    /// Returns `true` if no modifier is held.
    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }
}

/// A key on the keyboard, independent of the platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Key {
    /// A key that produces a character. Letters are lowercase.
    Char(char),
    /// Enter or Return.
    Enter,
    /// Space bar.
    Space,
    /// Tab.
    Tab,
    /// Escape.
    Escape,
    /// Backspace.
    Backspace,
    /// Forward delete.
    Delete,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// A function key, such as `Key::F(5)`.
    F(u8),
}

impl Key {
    /// Normalizes a character into a key.
    pub fn from_char(c: char) -> Self {
        if c == ' ' {
            Self::Space
        } else {
            Self::Char(c.to_lowercase().next().unwrap_or(c))
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{}", c.to_uppercase()),
            Self::F(n) => write!(f, "F{n}"),
            other => write!(f, "{other:?}"),
        }
    }
}

/// A keyboard shortcut.
///
/// [`Shortcut::primary`] uses Command on macOS and Control elsewhere, which
/// is what most application shortcuts want.
///
/// ```
/// use vide_core::{Key, Shortcut};
///
/// let save = Shortcut::primary('s');
/// let save_as = Shortcut::primary('s').shift();
/// assert_eq!("Mod+S".parse(), Ok(save));
/// assert_eq!("mod+shift+s".parse(), Ok(save_as));
/// assert_eq!("Escape".parse(), Ok(Shortcut::new(Key::Escape)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    key: Key,
    modifiers: Modifiers,
    primary: bool,
}

impl From<char> for Key {
    fn from(c: char) -> Self {
        Self::from_char(c)
    }
}

impl Shortcut {
    /// A key pressed without modifiers.
    pub fn new(key: impl Into<Key>) -> Self {
        let key = match key.into() {
            Key::Char(c) => Key::from_char(c),
            k => k,
        };
        Self {
            key,
            modifiers: Modifiers::NONE,
            primary: false,
        }
    }

    /// A key with the platform's main modifier: Command on macOS, Control
    /// on Windows and Linux.
    pub fn primary(key: impl Into<Key>) -> Self {
        Self {
            primary: true,
            ..Self::new(key)
        }
    }

    /// Also requires Shift.
    pub fn shift(mut self) -> Self {
        self.modifiers.shift = true;
        self
    }

    /// Also requires Control, on every platform.
    pub fn ctrl(mut self) -> Self {
        self.modifiers.ctrl = true;
        self
    }

    /// Also requires Alt (Option on macOS).
    pub fn alt(mut self) -> Self {
        self.modifiers.alt = true;
        self
    }

    /// Also requires Command, Windows or Super.
    pub fn meta(mut self) -> Self {
        self.modifiers.meta = true;
        self
    }

    /// Returns the key.
    pub fn key(&self) -> Key {
        self.key
    }

    /// Returns the modifiers this shortcut needs on a platform.
    pub fn modifiers(&self, convention: ShortcutConvention) -> Modifiers {
        let mut m = self.modifiers;
        if self.primary {
            match convention {
                ShortcutConvention::Command => m.meta = true,
                ShortcutConvention::Control => m.ctrl = true,
            }
        }
        m
    }

    /// Returns text for showing the shortcut to users, such as `Ctrl+S` or
    /// `Cmd+S`.
    pub fn label(&self, convention: ShortcutConvention) -> String {
        let m = self.modifiers(convention);
        let mac = convention == ShortcutConvention::Command;
        let mut parts = Vec::new();
        if m.ctrl {
            parts.push("Ctrl".to_owned());
        }
        if m.alt {
            parts.push(if mac { "Option" } else { "Alt" }.to_owned());
        }
        if m.shift {
            parts.push("Shift".to_owned());
        }
        if m.meta {
            parts.push(if mac { "Cmd" } else { "Super" }.to_owned());
        }
        parts.push(self.key.to_string());
        parts.join("+")
    }

    pub(crate) fn matches(&self, key: Key, modifiers: Modifiers, c: ShortcutConvention) -> bool {
        self.key == key && self.modifiers(c) == modifiers
    }
}

/// Which modifier [`Shortcut::primary`] stands for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShortcutConvention {
    /// Control, as on Windows and Linux.
    #[default]
    Control,
    /// Command, as on macOS.
    Command,
}

/// The error returned when a string is not a valid [`Shortcut`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseShortcutError(String);

impl fmt::Display for ParseShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid shortcut \"{}\"", self.0)
    }
}

impl std::error::Error for ParseShortcutError {}

impl FromStr for Shortcut {
    type Err = ParseShortcutError;

    /// Parses text such as `"Mod+Shift+S"`, `"Ctrl+Enter"` or `"F5"`.
    /// `Mod` means the platform's primary modifier.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ParseShortcutError(s.to_owned());
        let (mods, key) = if s == "+" {
            ("", "+")
        } else if let Some(m) = s.strip_suffix("++") {
            (m, "+")
        } else {
            s.rsplit_once('+').unwrap_or(("", s))
        };
        let lower = key.trim().to_lowercase();
        let mut chars = lower.chars();
        let key = match (chars.next(), chars.next()) {
            (Some(c), None) => Key::from_char(c),
            _ => match lower.as_str() {
                "enter" | "return" => Key::Enter,
                "space" => Key::Space,
                "tab" => Key::Tab,
                "esc" | "escape" => Key::Escape,
                "backspace" => Key::Backspace,
                "delete" | "del" => Key::Delete,
                "left" => Key::Left,
                "right" => Key::Right,
                "up" => Key::Up,
                "down" => Key::Down,
                "home" => Key::Home,
                "end" => Key::End,
                "pageup" => Key::PageUp,
                "pagedown" => Key::PageDown,
                other => match other.strip_prefix('f').and_then(|n| n.parse().ok()) {
                    Some(n @ 1..=24) => Key::F(n),
                    _ => return Err(err()),
                },
            },
        };
        let mut out = Self::new(key);
        if !mods.is_empty() {
            for m in mods.split('+') {
                out = match m.trim().to_lowercase().as_str() {
                    "mod" | "primary" => Self {
                        primary: true,
                        ..out
                    },
                    "shift" => out.shift(),
                    "ctrl" | "control" => out.ctrl(),
                    "alt" | "option" => out.alt(),
                    "meta" | "cmd" | "super" => out.meta(),
                    _ => return Err(err()),
                };
            }
        }
        Ok(out)
    }
}

/// An IME composition update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImeEvent {
    /// Preedit text. Empty when composition ends without a commit here.
    pub preedit: String,
    /// Cursor byte range inside `preedit`, if the IME reported one.
    pub cursor: Option<(usize, usize)>,
    /// `true` when this update commits text.
    pub commit: bool,
}

/// Text typed by the user, already translated for the keyboard layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextInputEvent {
    /// The characters to insert.
    pub text: String,
    /// Modifiers held.
    pub modifiers: Modifiers,
}

/// Raw input delivered to a [`Ui`](crate::Ui) by a window or a test.
///
/// Positions are in logical pixels from the top left of the window.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum InputEvent {
    /// The pointer moved.
    PointerMoved(Point),
    /// The pointer left the window.
    PointerLeft,
    /// A pointer button went down.
    PointerDown(PointerButton),
    /// A pointer button went up.
    PointerUp(PointerButton),
    /// The wheel or touchpad scrolled by this many logical pixels. Positive
    /// `y` moves the view down the content.
    Wheel(Point),
    /// A key went down or repeated.
    KeyDown {
        /// The key.
        key: Key,
        /// Whether this is an auto-repeat.
        repeat: bool,
    },
    /// A key went up.
    KeyUp(Key),
    /// The held modifiers changed.
    ModifiersChanged(Modifiers),
    /// The window gained or lost focus.
    WindowFocus(bool),
    /// Committed text from the keyboard or an input method.
    Text(TextInputEvent),
    /// An input method composition update.
    Ime(ImeEvent),
    /// Files dropped onto the window.
    FilesDropped(Vec<std::path::PathBuf>),
}

/// Details of a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerEvent {
    /// Position relative to the top left of the widget receiving the event.
    pub position: Point,
    /// Position relative to the top left of the window.
    pub window_position: Point,
    /// The button involved. [`PointerButton::Primary`] for movement.
    pub button: PointerButton,
    /// Modifiers held.
    pub modifiers: Modifiers,
}

/// Details of a click, whether by pointer or keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClickEvent {
    /// Position relative to the widget, or its center for keyboard clicks.
    pub position: Point,
    /// Modifiers held.
    pub modifiers: Modifiers,
    /// Whether the click came from the keyboard.
    pub keyboard: bool,
}

/// Details of a scroll event.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelEvent {
    /// Distance in logical pixels. Positive `y` moves down the content.
    pub delta: Point,
    /// Pointer position relative to the widget.
    pub position: Point,
    /// Modifiers held.
    pub modifiers: Modifiers,
}

/// Details of a key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// The key.
    pub key: Key,
    /// Modifiers held.
    pub modifiers: Modifiers,
    /// Whether this is an auto-repeat from holding the key.
    pub repeat: bool,
}

/// An event travelling through the widget tree.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// A pointer button went down.
    PointerDown(PointerEvent),
    /// A pointer button went up.
    PointerUp(PointerEvent),
    /// The pointer moved.
    PointerMove(PointerEvent),
    /// The pointer entered the widget. Sent only to that widget.
    PointerEnter,
    /// The pointer left the widget. Sent only to that widget.
    PointerLeave,
    /// The widget was clicked, or activated with Enter or Space.
    Click(ClickEvent),
    /// The wheel or touchpad scrolled.
    Wheel(WheelEvent),
    /// A key went down.
    KeyDown(KeyEvent),
    /// A key went up.
    KeyUp(KeyEvent),
    /// The widget gained keyboard focus. Sent only to that widget.
    FocusGained,
    /// The widget lost keyboard focus. Sent only to that widget.
    FocusLost,
    /// Text that should be inserted into the focused editor.
    TextInput(TextInputEvent),
    /// An input-method composition update for the focused editor.
    Ime(ImeEvent),
    /// Files dropped onto the window.
    FilesDropped(Vec<std::path::PathBuf>),
}

/// The direction an event is travelling.
///
/// Events travel from the root down to the target ([`Capture`](Self::Capture))
/// and then back up ([`Bubble`](Self::Bubble)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// On the way down from the root to the target.
    Capture,
    /// At the target and on the way back up to the root.
    Bubble,
}
