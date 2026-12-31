//! Clipboard access for widgets and tests.

use std::cell::RefCell;
use std::rc::Rc;

/// Reads and writes plain text on a clipboard.
pub trait Clipboard {
    /// Returns the current text, if any.
    fn text(&self) -> Option<String>;
    /// Replaces the clipboard contents.
    fn set_text(&self, text: &str);
}

/// In-memory clipboard used by headless tests and as a fallback.
#[derive(Clone, Debug, Default)]
pub struct MemoryClipboard {
    text: Rc<RefCell<Option<String>>>,
}

impl MemoryClipboard {
    /// Creates an empty clipboard.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Clipboard for MemoryClipboard {
    fn text(&self) -> Option<String> {
        self.text.borrow().clone()
    }

    fn set_text(&self, text: &str) {
        *self.text.borrow_mut() = Some(text.to_owned());
    }
}

/// Shared clipboard used by a [`Ui`](crate::Ui).
pub type SharedClipboard = Rc<dyn Clipboard>;
