//! Keeps the screenshots in `docs/book` in sync with the examples.
//!
//! Regenerate with `VIDE_UPDATE_SNAPSHOTS=1 cargo test -p vide-examples --test book_screenshots`.

use vide::prelude::*;
use vide_scene::{DisplayList, PhysicalSize};
use vide_test::{ScreenshotHarness, Tolerance, assert_matches_reference};

#[test]
fn book_screenshots_match_examples() {
    let hello = include_str!("hello_window.rs");
    let two = include_str!("two_windows.rs");
    // Each screenshot mirrors literals in its example.
    for (source, needle) in [
        (hello, ".size(640, 400)"),
        (hello, "Color::hex(0x00B8B0)"),
        (two, ".size(280, 360)"),
        (two, "oklch(75% 0.12 185)"),
    ] {
        assert!(
            source.contains(needle),
            "update this test: `{needle}` changed"
        );
    }

    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let shots = [
        ("hello_window", (640, 400), Color::hex(0x00B8B0)),
        (
            "two_windows",
            (280, 360),
            "oklch(75% 0.12 185)".parse().unwrap(),
        ),
    ];
    for (name, (w, h), color) in shots {
        let image = harness
            .capture(&DisplayList::new(color), PhysicalSize::new(w, h))
            .unwrap();
        let path = format!(
            "{}/../docs/book/src/images/{name}.png",
            env!("CARGO_MANIFEST_DIR")
        );
        assert_matches_reference(&image, path, Tolerance::default());
    }
    harness.finish();
}
