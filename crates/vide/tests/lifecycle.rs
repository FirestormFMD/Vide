//! Opens two windows through the public API, resizes one and closes both.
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
    let app = App::new("lifecycle")
        .pipeline_cache(false)
        .canvas_window(
            WindowOptions::new("Lifecycle A").size(400, 300),
            move |canvas| {
                counter.set(counter.get() + 1);
                canvas.quad(
                    Quad::new(canvas.bounds().inset(20.0), Color::hex(0x1E272D)).radius(12.0),
                );
                canvas.text_centered("Lifecycle", canvas.bounds(), &TextStyle::new().size(24.0));
            },
        )
        .window(
            WindowOptions::new("Lifecycle B")
                .size(320, 240)
                .background(Color::hex(0x00EACA)),
        );
    let report = vide::testing::run_lifecycle(app).expect("lifecycle run");
    println!("lifecycle: {report:?}");
    assert!(report.resized, "the window was not resized");
    assert!(report.frames_presented >= 3);
    assert!(
        paints.get() >= 2,
        "the canvas was not repainted after resizing"
    );
    assert!(report.validation_enabled || !flag("VIDE_REQUIRE_GPU"));
    assert!(report.validation_errors.is_empty());
}
