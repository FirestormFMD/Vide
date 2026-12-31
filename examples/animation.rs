//! Transitions, springs, enter and exit, and a short timeline.
//!
//! Run with `cargo run --example animation`.

use std::time::Duration;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Animation").window(options(), animation).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Animation").size(520, 420)
}

/// Builds the animation demo. Vide calls this once.
pub fn animation(cx: Cx) -> impl IntoElement {
    let shown = cx.signal(true);
    let width = cx.signal(180.0_f32);
    let pulse = cx.signal(0.35_f32);
    let done = cx.signal(false);

    let fade = Transition::ease_out(Duration::from_millis(180));
    let spring = Transition::spring();

    let background = cx.clone();
    let muted = cx.clone();
    let surface = cx.clone();
    let accent = cx.clone();
    let raised = cx.clone();
    let side = raised.clone();
    let pulse_cx = cx.clone();
    let width_cx = cx.clone();

    column()
        .fill()
        .padding(24)
        .gap(16)
        .background(move || background.theme().colors.background)
        .child(text("Animation").font_size(22).bold())
        .child(
            text("Change the card width, pulse the bar, and hide the panel.")
                .color(move || muted.theme().colors.muted),
        )
        .child(
            // ANCHOR: toggle
            row()
                .gap(12)
                .child(button("Toggle width").on_click(move |_| {
                    let next = if width.get() < 200.0 { 360.0 } else { 180.0 };
                    width_cx.animate(
                        width,
                        next,
                        Transition::ease_out(Duration::from_millis(220)),
                    );
                }))
                .child(button("Hide panel").on_click(move |_| shown.toggle()))
                .child(button("Pulse").on_click(move |_| {
                    done.set(false);
                    pulse_cx
                        .animate(pulse, 1.0, spring)
                        .on_complete(move || done.set(true));
                })),
            // ANCHOR_END: toggle
        )
        .child(
            row()
                .gap(12)
                .layout_animation(Transition::ease_out(Duration::from_millis(220)))
                .child(
                    column()
                        .id("card")
                        .height(88)
                        .width(move || width.get())
                        .padding(16)
                        .radius(12)
                        .background(move || surface.theme().colors.surface)
                        .transition(fade)
                        .child(text("This card eases to a new width.")),
                )
                .child(
                    column()
                        .id("side")
                        .height(88)
                        .width(72)
                        .radius(12)
                        .background(move || side.theme().colors.raised),
                ),
        )
        .child(
            column()
                .height(12)
                .width(move || 80.0 + pulse.get() * 220.0)
                .radius(6)
                .background(move || accent.theme().colors.accent)
                .transition(spring),
        )
        .child(text(move || {
            if done.get() {
                "Pulse finished"
            } else {
                "Pulse the accent bar with a spring"
            }
        }))
        .child(show(shown, move |_| {
            let raised = raised.clone();
            column()
                .id("panel")
                .padding(16)
                .radius(12)
                .background(move || raised.theme().colors.raised)
                .enter(fade)
                .exit(Transition::ease_in(Duration::from_millis(140)))
                .child(text("This panel fades in and out."))
        }))
}
