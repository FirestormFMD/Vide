//! Offscreen rendering compared with reference images.

use vide_scene::{Color, DisplayList, PhysicalSize};
use vide_test::{ScreenshotHarness, Tolerance, assert_matches_reference};

#[test]
fn clear_color_matches_reference() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let list = DisplayList::new(Color::hex(0x00EACA));
    let image = harness.capture(&list, PhysicalSize::new(64, 48)).unwrap();
    let reference = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reference/clear.png");
    assert_matches_reference(&image, reference, Tolerance::default());
    harness.finish();
}

#[test]
fn colors_survive_the_round_trip() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    for color in [
        Color::BLACK,
        Color::WHITE,
        Color::rgb(1, 127, 254),
        Color::rgb(200, 30, 90),
    ] {
        let image = harness
            .capture(&DisplayList::new(color), PhysicalSize::new(7, 5))
            .unwrap();
        for pixel in image.pixels().as_chunks::<4>().0.iter() {
            for (got, want) in pixel.iter().zip(color.to_rgba8()) {
                assert!(got.abs_diff(want) <= 1, "{pixel:?} != {color:?}");
            }
        }
    }
    harness.finish();
}

#[test]
fn device_supports_descriptor_indexing() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let adapter = harness.adapter();
    println!("{adapter}: {:?}", adapter.descriptor_indexing);
    let d = adapter.descriptor_indexing;
    assert!(
        d.non_uniform_sampled_images
            && d.runtime_array
            && d.partially_bound
            && d.update_after_bind
            && d.update_unused_while_pending
    );
    harness.finish();
}
