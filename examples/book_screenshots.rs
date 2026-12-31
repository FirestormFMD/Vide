//! Keeps the screenshots in `docs/book` in sync with the examples.
//!
//! Regenerate with `VIDE_UPDATE_SNAPSHOTS=1 cargo test -p vide-examples --test book_screenshots`.

#[allow(dead_code)]
#[path = "hello_canvas.rs"]
mod hello_canvas;
#[allow(dead_code)]
#[path = "mock_interface.rs"]
mod mock_interface;
#[allow(dead_code)]
#[path = "shapes.rs"]
mod shapes;
#[allow(dead_code)]
#[path = "text.rs"]
mod text;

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

type Example = (&'static str, fn() -> WindowOptions, fn(&mut Canvas));

fn capture(
    harness: &ScreenshotHarness,
    (_, options, draw): Example,
    scale: f32,
) -> vide_test::Image {
    let (list, size) = vide::testing::paint(&options(), scale, draw);
    harness.capture(&list, size).unwrap()
}

const MOCK: Example = (
    "mock_interface",
    mock_interface::options,
    mock_interface::draw,
);

#[test]
fn canvas_screenshots_match_examples() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    assert!(include_str!("hello_canvas.rs").contains(".size(360, 200)"));
    let examples: [Example; 4] = [
        (
            "hello_canvas",
            || WindowOptions::new("Canvas").size(360, 200),
            hello_canvas::draw,
        ),
        ("shapes", shapes::options, shapes::draw),
        ("text", text::options, text::draw),
        MOCK,
    ];
    for example in examples {
        let path = format!(
            "{}/../docs/book/src/images/{}.png",
            env!("CARGO_MANIFEST_DIR"),
            example.0
        );
        assert_matches_reference(&capture(&harness, example, 1.0), path, Tolerance::default());
    }
    harness.finish();
}

#[test]
fn mock_interface_matches_at_every_scale() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    for (percent, scale) in [(100, 1.0), (150, 1.5), (200, 2.0)] {
        let path = format!(
            "{}/reference/mock_interface_{percent}.png",
            env!("CARGO_MANIFEST_DIR")
        );
        assert_matches_reference(&capture(&harness, MOCK, scale), path, Tolerance::default());
    }
    harness.finish();
}
