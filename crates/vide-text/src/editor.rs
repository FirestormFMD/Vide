//! Plain-text editing built on Parley's editor.

use parley::editing::PlainEditor;
use vide_scene::{DisplayList, Point, Rect};

use crate::{TextStyle, TextSystem};

/// A single-style text buffer with caret, selection and IME composition.
///
/// Widgets keep a `TextEditor` and drive it through [`TextSystem`]. The
/// editor's layout is in physical pixels; geometry returned here is in
/// logical pixels relative to the text origin.
pub struct TextEditor {
    inner: PlainEditor<u32>,
    style: TextStyle,
    wrap: bool,
    width: Option<f32>,
    scale: f32,
}

impl std::fmt::Debug for TextEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEditor")
            .field("text", &self.inner.raw_text())
            .finish_non_exhaustive()
    }
}

impl Default for TextEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEditor {
    /// Creates an empty editor.
    pub fn new() -> Self {
        Self {
            inner: PlainEditor::new(14.0),
            style: TextStyle::new(),
            wrap: false,
            width: None,
            scale: 1.0,
        }
    }

    /// Returns the text, excluding any in-progress IME preedit.
    pub fn text(&self) -> String {
        self.inner.text().to_string()
    }

    /// Returns the raw buffer, including IME preedit.
    pub fn raw_text(&self) -> &str {
        self.inner.raw_text()
    }

    /// Replaces the text and moves the caret to the end.
    pub fn set_text(&mut self, text: &str) {
        if self.inner.raw_text() != text {
            self.inner.set_text(text);
        }
    }

    /// Returns the selected text, if the selection is not empty.
    pub fn selected_text(&self) -> Option<String> {
        self.inner.selected_text().map(str::to_owned)
    }

    /// Returns `true` while an IME composition is active.
    pub fn is_composing(&self) -> bool {
        self.inner.is_composing()
    }

    /// Prepares the editor for measurement or painting.
    pub fn prepare(
        &mut self,
        text: &mut TextSystem,
        style: &TextStyle,
        width: Option<f32>,
        scale: f32,
        wrap: bool,
    ) {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if self.style != *style {
            self.style = style.clone();
            let styles = self.inner.edit_styles();
            for property in crate::properties(style, 0, scale) {
                styles.insert(property);
            }
        }
        if (self.scale - scale).abs() > f32::EPSILON {
            self.inner.set_scale(scale);
            self.scale = scale;
        }
        let width = if wrap {
            width.map(|w| w.max(0.0) * scale)
        } else {
            None
        };
        if self.width != width || self.wrap != wrap {
            self.inner.set_width(width);
            self.width = width;
            self.wrap = wrap;
        }
        text.refresh_editor(&mut self.inner);
    }

    /// Size of the laid-out text in logical pixels.
    pub fn size(&self) -> vide_scene::Size {
        let layout = match self.inner.try_layout() {
            Some(layout) => layout,
            None => return vide_scene::Size::default(),
        };
        vide_scene::Size::new(layout.width() / self.scale, layout.height() / self.scale)
    }

    /// Inserts `s`, replacing the selection.
    pub fn insert(&mut self, text: &mut TextSystem, s: &str) {
        text.with_editor(&mut self.inner, |d| d.insert_or_replace_selection(s));
    }

    /// Deletes the selection or the cluster before the caret.
    pub fn backspace(&mut self, text: &mut TextSystem) {
        text.with_editor(&mut self.inner, |d| d.backdelete());
    }

    /// Deletes the selection or the cluster after the caret.
    pub fn delete(&mut self, text: &mut TextSystem) {
        text.with_editor(&mut self.inner, |d| d.delete());
    }

    /// Moves the caret left, or extends the selection when `select` is true.
    pub fn left(&mut self, text: &mut TextSystem, select: bool) {
        text.with_editor(&mut self.inner, |d| {
            if select {
                d.select_left();
            } else {
                d.move_left();
            }
        });
    }

    /// Moves the caret right, or extends the selection when `select` is true.
    pub fn right(&mut self, text: &mut TextSystem, select: bool) {
        text.with_editor(&mut self.inner, |d| {
            if select {
                d.select_right();
            } else {
                d.move_right();
            }
        });
    }

    /// Moves the caret up one line.
    pub fn up(&mut self, text: &mut TextSystem, select: bool) {
        text.with_editor(&mut self.inner, |d| {
            if select {
                d.select_up();
            } else {
                d.move_up();
            }
        });
    }

    /// Moves the caret down one line.
    pub fn down(&mut self, text: &mut TextSystem, select: bool) {
        text.with_editor(&mut self.inner, |d| {
            if select {
                d.select_down();
            } else {
                d.move_down();
            }
        });
    }

    /// Moves the caret to the start of the line or text.
    pub fn home(&mut self, text: &mut TextSystem, select: bool, all: bool) {
        text.with_editor(&mut self.inner, |d| match (select, all) {
            (true, true) => d.select_to_text_start(),
            (true, false) => d.select_to_line_start(),
            (false, true) => d.move_to_text_start(),
            (false, false) => d.move_to_line_start(),
        });
    }

    /// Moves the caret to the end of the line or text.
    pub fn end(&mut self, text: &mut TextSystem, select: bool, all: bool) {
        text.with_editor(&mut self.inner, |d| match (select, all) {
            (true, true) => d.select_to_text_end(),
            (true, false) => d.select_to_line_end(),
            (false, true) => d.move_to_text_end(),
            (false, false) => d.move_to_line_end(),
        });
    }

    /// Selects every character.
    pub fn select_all(&mut self, text: &mut TextSystem) {
        text.with_editor(&mut self.inner, |d| d.select_all());
    }

    /// Places the caret at a point in logical pixels from the text origin.
    pub fn move_to_point(&mut self, text: &mut TextSystem, x: f32, y: f32, extend: bool) {
        let (x, y) = (x * self.scale, y * self.scale);
        text.with_editor(&mut self.inner, |d| {
            if extend {
                d.extend_selection_to_point(x, y);
            } else {
                d.move_to_point(x, y);
            }
        });
    }

    /// Starts or updates IME preedit text.
    pub fn set_compose(
        &mut self,
        text: &mut TextSystem,
        preedit: &str,
        cursor: Option<(usize, usize)>,
    ) {
        text.with_editor(&mut self.inner, |d| d.set_compose(preedit, cursor));
    }

    /// Commits IME composition, inserting `commit` when it is not empty.
    pub fn finish_compose(&mut self, text: &mut TextSystem, commit: &str) {
        text.with_editor(&mut self.inner, |d| {
            d.clear_compose();
            if !commit.is_empty() {
                d.insert_or_replace_selection(commit);
            } else {
                d.finish_compose();
            }
        });
    }

    /// Cancels IME composition.
    pub fn clear_compose(&mut self, text: &mut TextSystem) {
        text.with_editor(&mut self.inner, |d| d.clear_compose());
    }

    /// Selection rectangles in logical pixels from the text origin.
    pub fn selection_rects(&self) -> Vec<Rect> {
        self.inner
            .selection_geometry()
            .into_iter()
            .map(|(b, _)| logical(b, self.scale))
            .collect()
    }

    /// Caret rectangle in logical pixels from the text origin.
    pub fn caret(&self) -> Option<Rect> {
        self.inner
            .cursor_geometry(1.5 * self.scale)
            .map(|b| logical(b, self.scale))
    }

    /// Area used to place the IME candidate window, in logical pixels.
    pub fn ime_area(&self) -> Rect {
        logical(self.inner.ime_cursor_area(), self.scale)
    }

    /// Draws the text at `origin` in window coordinates.
    pub fn draw(
        &mut self,
        text: &mut TextSystem,
        origin: Point,
        color: vide_scene::Color,
        list: &mut DisplayList,
    ) {
        text.refresh_editor(&mut self.inner);
        if let Some(layout) = self.inner.try_layout() {
            text.draw_layout(layout, origin, color, self.scale, list);
        }
    }
}

fn logical(b: parley::BoundingBox, scale: f32) -> Rect {
    Rect::new(
        (b.x0 as f32) / scale,
        (b.y0 as f32) / scale,
        ((b.x1 - b.x0) as f32) / scale,
        ((b.y1 - b.y0) as f32) / scale,
    )
}
