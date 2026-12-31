//! Operating-system clipboard access.

use std::cell::RefCell;

/// A connection to the system clipboard.
///
/// Keep one instance alive for the life of the application. On Linux the
/// clipboard contents can disappear when the last owner is dropped.
#[derive(Clone)]
pub struct SystemClipboard {
    inner: std::rc::Rc<RefCell<arboard::Clipboard>>,
}

impl SystemClipboard {
    /// Opens the system clipboard.
    ///
    /// Returns `None` when the platform clipboard is unavailable.
    pub fn new() -> Option<Self> {
        arboard::Clipboard::new().ok().map(|inner| Self {
            inner: std::rc::Rc::new(RefCell::new(inner)),
        })
    }

    /// Returns the current plain text, if the clipboard holds any.
    pub fn text(&self) -> Option<String> {
        self.inner.borrow_mut().get_text().ok()
    }

    /// Replaces the clipboard contents with `text`.
    pub fn set_text(&self, text: &str) {
        let _ = self.inner.borrow_mut().set_text(text);
    }
}

impl std::fmt::Debug for SystemClipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemClipboard").finish_non_exhaustive()
    }
}
