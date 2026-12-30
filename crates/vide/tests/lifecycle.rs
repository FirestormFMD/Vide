//! Opens two windows through the public API, resizes one and closes both.
//! Runs on the main thread, as window systems require.

use vide::prelude::*;

fn main() {
    let flag = |name: &str| std::env::var(name).is_ok_and(|v| !v.is_empty() && v != "0");
    if !flag("VIDE_WINDOW_TESTS") {
        println!("lifecycle: skipped (set VIDE_WINDOW_TESTS=1 to run)");
        return;
    }
    let app = App::new("lifecycle")
        .window(WindowOptions::new("Lifecycle A").size(400, 300))
        .window(
            WindowOptions::new("Lifecycle B")
                .size(320, 240)
                .background(Color::hex(0x00EACA)),
        );
    let report = vide::testing::run_lifecycle(app).expect("lifecycle run");
    println!("lifecycle: {report:?}");
    assert!(report.resized, "the window was not resized");
    assert!(report.frames_presented >= 3);
    assert!(report.validation_enabled || !flag("VIDE_REQUIRE_GPU"));
    assert!(report.validation_errors.is_empty());
}
