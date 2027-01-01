//! Text fields and text areas.

use vide_core::{
    Accessibility, Cursor, Cx, Element, Event, EventCx, IntoProp, Invalidate, Key, MeasureCx,
    Modifiers, PaintCx, PointerEvent, Role, ShortcutConvention, Signal, Style, Widget, WidgetState,
};
use vide_scene::{Point, Rect, Size};
use vide_text::{TextEditor, TextStyle};

/// A single-line or multi-line text editor. Created by [`text_field`] or [`text_area`].
pub struct TextField {
    value: Signal<String>,
    editor: TextEditor,
    placeholder: String,
    multiline: bool,
    scroll: Point,
    ime: Option<Rect>,
    origin: Point,
}

impl std::fmt::Debug for TextField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextField")
            .field("multiline", &self.multiline)
            .finish_non_exhaustive()
    }
}

/// A single-line text field bound to `value`.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{TextFieldExt, text_field};
///
/// let mut ui = TestUi::new(|cx| {
///     let name = cx.signal(String::new());
///     text_field(name).placeholder("Name").label("Name")
/// });
/// ui.click("Name");
/// ```
pub fn text_field(value: Signal<String>) -> Element<TextField> {
    field(value, false)
}

/// A multi-line text area bound to `value`.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{TextFieldExt, text_area};
///
/// let mut ui = TestUi::new(|cx| {
///     let notes = cx.signal(String::new());
///     text_area(notes).placeholder("Notes").label("Notes")
/// });
/// ui.click("Notes");
/// ui.type_text("Hello");
/// assert_eq!(ui.get("Notes").accessibility.value.as_deref(), Some("Hello"));
/// ```
pub fn text_area(value: Signal<String>) -> Element<TextField> {
    field(value, true).height(120)
}

fn field(value: Signal<String>, multiline: bool) -> Element<TextField> {
    Element::new(TextField {
        value,
        editor: TextEditor::new(),
        placeholder: String::new(),
        multiline,
        scroll: Point::ZERO,
        ime: None,
        origin: Point::ZERO,
    })
    .padding(vide_core::Insets::xy(10.0, 8.0))
    .min_width(120)
    .height(if multiline { 120 } else { 36 })
    .focusable(true)
    .cursor(Cursor::Text)
    .bind(
        vide_core::Prop::bound(move || value.get()),
        Invalidate::Layout,
        |f, v| {
            if f.editor.text() != v {
                f.editor.set_text(&v);
            }
        },
    )
}

/// Options for text fields and areas.
pub trait TextFieldExt: Sized {
    /// Hint shown while the field is empty.
    fn placeholder<M>(self, text: impl IntoProp<String, M>) -> Self;
}

impl TextFieldExt for Element<TextField> {
    fn placeholder<M>(self, text: impl IntoProp<String, M>) -> Self {
        self.bind(text.into_prop(), Invalidate::Paint, |f, v| {
            f.placeholder = v;
        })
    }
}

impl TextField {
    fn style_for(cx_style: &Style) -> TextStyle {
        TextStyle {
            family: cx_style.font_family.clone(),
            font_size: cx_style.font_size,
            weight: cx_style.font_weight,
            color: cx_style.text_color,
            ..TextStyle::default()
        }
    }

    fn sync_out(&self) {
        let text = self.editor.text();
        if self.value.get() != text {
            self.value.set(text);
        }
    }

    fn primary(modifiers: Modifiers) -> bool {
        match Cx::current().shortcut_convention() {
            ShortcutConvention::Command => modifiers.meta,
            ShortcutConvention::Control => modifiers.ctrl,
        }
    }

    fn edit_key(&mut self, cx: &mut EventCx, key: Key, modifiers: Modifiers) -> bool {
        let select = modifiers.shift;
        let all = modifiers.ctrl || modifiers.meta;
        match key {
            Key::Backspace => cx.with_text(|t| self.editor.backspace(t)),
            Key::Delete => cx.with_text(|t| self.editor.delete(t)),
            Key::Left => cx.with_text(|t| self.editor.left(t, select)),
            Key::Right => cx.with_text(|t| self.editor.right(t, select)),
            Key::Up if self.multiline => cx.with_text(|t| self.editor.up(t, select)),
            Key::Down if self.multiline => cx.with_text(|t| self.editor.down(t, select)),
            Key::Home => cx.with_text(|t| self.editor.home(t, select, all)),
            Key::End => cx.with_text(|t| self.editor.end(t, select, all)),
            Key::Char('a') if Self::primary(modifiers) => {
                cx.with_text(|t| self.editor.select_all(t));
            }
            Key::Char('c') if Self::primary(modifiers) => {
                if let Some(text) = self.editor.selected_text() {
                    Cx::current().set_clipboard_text(&text);
                }
            }
            Key::Char('x') if Self::primary(modifiers) => {
                if let Some(text) = self.editor.selected_text() {
                    Cx::current().set_clipboard_text(&text);
                    cx.with_text(|t| self.editor.insert(t, ""));
                }
            }
            Key::Char('v') if Self::primary(modifiers) => {
                if let Some(text) = Cx::current().clipboard_text() {
                    let insert = if self.multiline {
                        text
                    } else {
                        text.replace(['\n', '\r'], " ")
                    };
                    cx.with_text(|t| self.editor.insert(t, &insert));
                }
            }
            Key::Enter if self.multiline => cx.with_text(|t| self.editor.insert(t, "\n")),
            Key::Enter | Key::Tab | Key::Escape => return false,
            _ => return false,
        }
        self.sync_out();
        cx.request_layout();
        true
    }
}

impl Widget for TextField {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        let style = Self::style_for(cx.style());
        let width = cx.width().definite();
        let scale = cx.scale();
        self.editor
            .prepare(cx.text_system(), &style, width, scale, self.multiline);
        let size = self.editor.size();
        let height = if self.multiline {
            size.height.max(style.font_size * 1.4)
        } else {
            style.font_size * 1.4
        };
        Size::new(width.unwrap_or(size.width.max(40.0)), height)
    }

    fn style(&self, state: WidgetState, style: &mut Style) {
        let colors = style.theme.colors;
        style.background = colors.surface.into();
        style.border_width = 1.0;
        style.border_color = if state.focused {
            colors.accent
        } else {
            colors.line
        };
        style.corners = vide_scene::Corners::all(style.theme.radii.md);
        style.text_color = colors.text;
        if matches!(
            style.theme.look,
            vide_core::ControlLook::Bevel | vide_core::ControlLook::Aero
        ) {
            style.bevel = vide_core::Bevel::Sunken;
        }
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        match event {
            Event::PointerDown(PointerEvent { position, .. }) => {
                cx.request_focus();
                cx.capture_pointer();
                let local = Point::new(position.x + self.scroll.x, position.y + self.scroll.y);
                cx.with_text(|t| {
                    self.editor.move_to_point(t, local.x, local.y, false);
                });
                cx.request_paint();
            }
            Event::PointerMove(PointerEvent { position, .. }) if cx.state().pressed => {
                let local = Point::new(position.x + self.scroll.x, position.y + self.scroll.y);
                cx.with_text(|t| self.editor.move_to_point(t, local.x, local.y, true));
                cx.request_paint();
            }
            Event::KeyDown(k) if self.edit_key(cx, k.key, k.modifiers) => {
                cx.prevent_default();
                cx.stop_propagation();
            }
            Event::TextInput(input)
                if !input.text.is_empty() && !Self::primary(input.modifiers) =>
            {
                let text = if self.multiline {
                    input.text.clone()
                } else {
                    input.text.replace(['\n', '\r'], "")
                };
                if !text.is_empty() {
                    cx.with_text(|t| self.editor.insert(t, &text));
                    self.sync_out();
                    cx.request_layout();
                }
                cx.prevent_default();
            }
            Event::Ime(ime) => {
                if ime.commit {
                    cx.with_text(|t| self.editor.finish_compose(t, &ime.preedit));
                    self.sync_out();
                } else if ime.preedit.is_empty() {
                    cx.with_text(|t| self.editor.clear_compose(t));
                } else {
                    cx.with_text(|t| self.editor.set_compose(t, &ime.preedit, ime.cursor));
                }
                cx.request_layout();
                cx.prevent_default();
            }
            Event::FocusGained | Event::FocusLost => cx.request_paint(),
            _ => {}
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let style = Self::style_for(cx.style());
        let content = cx.content();
        let scale = cx.scale();
        self.editor.prepare(
            cx.text_system(),
            &style,
            Some(content.width),
            scale,
            self.multiline,
        );
        if let Some(caret) = self.editor.caret() {
            if caret.x < self.scroll.x {
                self.scroll.x = caret.x;
            } else if caret.x + caret.width > self.scroll.x + content.width {
                self.scroll.x = caret.x + caret.width - content.width;
            }
            if self.multiline {
                if caret.y < self.scroll.y {
                    self.scroll.y = caret.y;
                } else if caret.y + caret.height > self.scroll.y + content.height {
                    self.scroll.y = caret.y + caret.height - content.height;
                }
            } else {
                self.scroll.y = 0.0;
            }
        }
        self.origin = Point::new(content.x - self.scroll.x, content.y - self.scroll.y);
        let colors = cx.style().theme.colors;
        let focused = cx.state().focused;
        cx.clip(content, 0.0, |cx| {
            if focused {
                for rect in self.editor.selection_rects() {
                    cx.fill_rect(
                        Rect::new(
                            self.origin.x + rect.x,
                            self.origin.y + rect.y,
                            rect.width,
                            rect.height.max(style.font_size),
                        ),
                        colors.selection,
                    );
                }
            }
            let empty = self.editor.raw_text().is_empty();
            if empty && !self.placeholder.is_empty() {
                let layout = cx.layout_text(
                    &self.placeholder,
                    &TextStyle {
                        color: colors.muted,
                        ..style.clone()
                    },
                    &vide_text::TextOptions::new(),
                );
                cx.draw_text(&layout, self.origin);
            } else {
                cx.draw_editor(&mut self.editor, self.origin, colors.text);
            }
            if focused && let Some(caret) = self.editor.caret() {
                cx.fill_rect(
                    Rect::new(
                        self.origin.x + caret.x,
                        self.origin.y + caret.y,
                        caret.width.max(1.5),
                        caret.height.max(style.font_size),
                    ),
                    colors.caret,
                );
            }
        });
        self.ime = self.editor.caret().map(|caret| {
            Rect::new(
                self.origin.x + caret.x,
                self.origin.y + caret.y,
                caret.width.max(1.0),
                caret.height.max(style.font_size),
            )
        });
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = if self.multiline {
            Role::TextArea
        } else {
            Role::TextInput
        };
        info.value = Some(self.editor.text());
    }

    fn focusable(&self) -> bool {
        true
    }

    fn wants_ime(&self) -> bool {
        true
    }

    fn ime_area(&self) -> Option<Rect> {
        self.ime
    }

    fn cursor(&self) -> Option<Cursor> {
        Some(Cursor::Text)
    }
}
