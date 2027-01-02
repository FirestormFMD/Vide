use vide_core::{
    Accessibility, Element, Insets, IntoProp, Invalidate, MeasureCx, PaintCx, Role, Style, Widget,
    WidgetState,
};
use vide_scene::{Color, Corners, Size};

use crate::text::TextBlock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Normal,
    Primary,
    Subtle,
}

/// A push button. Created by [`button`].
///
/// Buttons respond to clicks and, when focused, to Enter and Space.
#[derive(Debug)]
pub struct Button {
    label: TextBlock,
    kind: Kind,
}

impl std::fmt::Debug for TextBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Creates a push button with a text label.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_test::TestUi;
/// use vide_widgets::{button, text};
///
/// let mut ui = TestUi::new(|cx| {
///     let count = cx.signal(0);
///     column()
///         .child(text(count))
///         .child(button("Add").on_click(move |_| count.update(|c| *c += 1)))
/// });
/// ui.click("Add");
/// assert!(ui.exists("1"));
/// ```
pub fn button<M>(label: impl IntoProp<String, M>) -> Element<Button> {
    Element::new(Button {
        label: TextBlock::single_line(String::new()),
        kind: Kind::Normal,
    })
    .padding(Insets::xy(14.0, 8.0))
    .bind(label.into_prop(), Invalidate::Layout, |b, v| {
        b.label.set_text(v);
    })
}

impl Button {
    /// Returns the label.
    pub fn label(&self) -> &str {
        self.label.as_str()
    }

    /// Replaces the label. Use through [`Handle::update`](vide_core::Handle::update).
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label.set_text(label.into());
    }
}

impl Widget for Button {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> Size {
        self.label.measure(cx)
    }

    fn style(&self, state: WidgetState, style: &mut Style) {
        let colors = style.theme.colors;
        let (base, hover, press, fg) = match self.kind {
            Kind::Normal => (
                colors.raised,
                colors.raised_hover,
                colors.raised_press,
                colors.text,
            ),
            Kind::Primary => (
                colors.accent,
                colors.accent_hover,
                colors.accent_press,
                colors.on_accent,
            ),
            Kind::Subtle => (
                Color::TRANSPARENT,
                colors.raised.with_alpha(0.7),
                colors.raised_press,
                colors.text,
            ),
        };
        let mut fill = if state.disabled {
            base
        } else if state.pressed && state.hovered {
            press
        } else if state.hovered {
            hover
        } else {
            base
        };
        let mut fg = fg;
        if state.disabled {
            fill = fill.with_alpha(fill.to_f32()[3] * 0.4);
            fg = colors.muted.with_alpha(0.6);
        }
        if state.selected && !state.disabled {
            fill = colors.accent;
            fg = colors.on_accent;
        }
        style.background = fill.into();
        style.text_color = fg;
        style.font_weight = 550;
        style.corners = Corners::all(style.theme.radii.md);
        if self.kind == Kind::Normal && !state.selected {
            style.border_width = 1.0;
            style.border_color = colors.line;
        }
        if state.selected {
            style.border_width = 1.0;
            style.border_color = colors.indicator();
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.label.paint(cx, true);
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Button;
        info.label = self.label.as_str().to_owned();
    }

    fn stretches(&self) -> bool {
        false
    }

    fn focusable(&self) -> bool {
        true
    }

    fn clickable(&self) -> bool {
        true
    }
}

/// Options for [`button`] elements.
pub trait ButtonExt: Sized {
    /// Emphasizes the button with the accent color.
    fn primary(self) -> Self;
    /// Draws the button without a background until hovered.
    fn subtle(self) -> Self;
}

impl ButtonExt for Element<Button> {
    fn primary(self) -> Self {
        self.bind(
            vide_core::Prop::Fixed(Kind::Primary),
            Invalidate::Style,
            |b, k| {
                b.kind = k;
            },
        )
    }

    fn subtle(self) -> Self {
        self.bind(
            vide_core::Prop::Fixed(Kind::Subtle),
            Invalidate::Style,
            |b, k| {
                b.kind = k;
            },
        )
    }
}
