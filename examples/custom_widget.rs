//! A custom slider widget, direct updates through handles, timers and
//! background work.
//!
//! Run with `cargo run --example custom_widget`.

use std::time::Duration;

use vide::custom::*;
use vide::prelude::*;
use vide::{KeyEvent, PointerEvent};

fn main() -> vide::Result<()> {
    App::new("Mixer").window(options(), mixer).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Mixer").size(420, 290)
}

// ANCHOR: widget
/// A horizontal slider from 0 to 1.
struct Level {
    value: Signal<f32>,
    dragging: bool,
}

impl Level {
    fn follow(&self, cx: &EventCx, e: &PointerEvent) {
        let width = cx.bounds().width.max(1.0);
        self.value
            .set_if_changed((e.position.x / width).clamp(0.0, 1.0));
    }
}

impl Widget for Level {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
        Size::new(200.0, 24.0)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.bounds();
        let v = self.value.get_untracked();
        let track = Rect::new(b.x, b.center().y - 3.0, b.width, 6.0);
        let colors = cx.style().theme.colors;
        cx.quad(Quad::new(track, colors.raised).radius(3.0));
        let filled = Rect::new(track.x, track.y, track.width * v, 6.0);
        cx.quad(Quad::new(filled, colors.accent).radius(3.0));
        let knob = Rect::new(b.x + (b.width - 16.0) * v, b.center().y - 8.0, 16.0, 16.0);
        cx.quad(Quad::new(knob, Color::WHITE).radius(8.0));
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        match event {
            Event::PointerDown(e) => {
                self.dragging = true;
                cx.capture_pointer();
                self.follow(cx, e);
            }
            Event::PointerMove(e) if self.dragging => self.follow(cx, e),
            Event::PointerUp(_) => self.dragging = false,
            Event::KeyDown(KeyEvent { key, .. }) if matches!(key, Key::Left | Key::Right) => {
                let step = if *key == Key::Right { 0.05 } else { -0.05 };
                self.value.update(|v| *v = (*v + step).clamp(0.0, 1.0));
                cx.prevent_default();
            }
            _ => {}
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Slider;
        info.value = Some(format!("{:.0}%", self.value.get_untracked() * 100.0));
    }

    fn focusable(&self) -> bool {
        true
    }
}

fn level(name: &str, value: Signal<f32>) -> Element<Level> {
    Element::new(Level {
        value,
        dragging: false,
    })
    // Repaint whenever the value changes, whoever changed it.
    .bind(
        Prop::bound(move || value.get()),
        Invalidate::Paint,
        |_, _| {},
    )
    .radius(6)
    .label(name)
}
// ANCHOR_END: widget

/// Builds the mixer.
pub fn mixer(cx: Cx) -> impl IntoElement {
    let volume = cx.signal(0.6f32);
    let status = cx.signal(String::from("Drag the slider or use the arrow keys"));

    // ANCHOR: handle
    let mute = Handle::new();
    let target = mute.clone();
    let lock = button("Lock mute").on_click(move |_| target.set_enabled(false));
    let mute_button = button("Mute")
        .handle(&mute)
        .on_click(move |_| volume.set(0.0));
    // ANCHOR_END: handle

    // ANCHOR: spawn
    let analyze = button("Analyze").primary().on_click(move |_| {
        status.set("Analyzing…".into());
        let level = volume.get_untracked();
        let later = cx.clone();
        cx.spawn(
            move || {
                std::thread::sleep(Duration::from_millis(400));
                20.0 * level.max(0.001).log10()
            },
            move |db| {
                status.set(format!("Peak level {db:.1} dB"));
                later.after(Duration::from_secs(3), move || status.set("Ready".into()));
            },
        );
    });
    // ANCHOR_END: spawn

    column()
        .padding(24)
        .gap(16)
        .child(text("Mixer").font_size(24).bold())
        .child(
            row().child(text("Volume")).child(spacer()).child(
                text(move || format!("{:.0}%", volume.get() * 100.0))
                    .color(move || Cx::current().theme().colors.muted),
            ),
        )
        .child(level("Volume", volume))
        .child(row().gap(8).child(analyze).child(mute_button).child(lock))
        .child(
            text(status)
                .color(move || Cx::current().theme().colors.muted)
                .id("status"),
        )
}
