//! Opens windows through the public API, resizes one and closes them all.
//! Runs on the main thread, as window systems require.

use vide::prelude::*;

fn main() {
    let flag = |name: &str| std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0");
    if !flag("VIDE_WINDOW_TESTS") {
        println!("lifecycle: skipped (set VIDE_WINDOW_TESTS=1 to run)");
        return;
    }
    let paints = std::rc::Rc::new(std::cell::Cell::new(0));
    let counter = paints.clone();
    let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
    let clicked = clicks.clone();
    let app = App::new("lifecycle")
        .pipeline_cache(false)
        .window(
            WindowOptions::new("Lifecycle A").size(400, 300),
            move |cx| {
                let count = cx.signal(0);
                column()
                    .center()
                    .gap(8)
                    .child(text(count))
                    .child(button("Add").on_click(move |_| {
                        clicked.set(clicked.get() + 1);
                        count.update(|c| *c += 1);
                    }))
            },
        )
        .window(
            WindowOptions::new("Lifecycle C")
                .size(320, 240)
                .decorations(Decorations::Custom)
                .shadow(WindowShadow::default().offset(4.0, 6.0)),
            |_| column().fill().child(title_bar("Lifecycle C")),
        )
        .canvas_window(
            WindowOptions::new("Lifecycle B").size(320, 240),
            move |canvas| {
                counter.set(counter.get() + 1);
                canvas.quad(
                    Quad::new(canvas.bounds().inset(20.0), Color::hex(0x1E272D)).radius(12.0),
                );
                canvas.text_centered("Lifecycle", canvas.bounds(), &TextStyle::new().size(24.0));
            },
        );

    let report = vide::testing::run_lifecycle(app).expect("lifecycle run");
    println!("lifecycle: {report:?}");
    assert!(report.resized, "the window was not resized");
    assert!(report.frames_presented >= 3);
    assert!(paints.get() >= 1, "the canvas was not painted");
    assert_eq!(clicks.get(), 1, "keyboard input did not reach the button");
    assert!(report.ui_frames >= 3, "the widget tree was not redrawn");
    assert_eq!(report.idle_frames, 0, "the app kept redrawing while idle");
    assert!(report.validation_enabled || !flag("VIDE_REQUIRE_GPU"));
    assert!(report.validation_errors.is_empty());
}
