//! Headless tests for image, model and video widgets.

use std::path::PathBuf;
use std::time::Duration;

use vide_core::Role;
use vide_test::TestUi;
use vide_widgets::{
    ImageExt, ModelExt, ModelProjection, VideoExt, image, model_cube, video, video_player,
};

#[test]
fn image_loads_pixels_off_the_ui_thread() {
    let mut ui =
        TestUi::new(|_| image(vide_media::ImageSource::pixels(2, 2, vec![255; 16])).alt("Swatch"));
    ui.wait_for_tasks();
    let widget = ui.get("Swatch");
    assert_eq!(widget.accessibility.role, Role::Image);
    assert_eq!(widget.accessibility.value, None);
}

#[test]
fn missing_image_reports_an_error() {
    let mut ui = TestUi::new(|_| image("definitely-missing-vide-image.png").alt("Missing"));
    ui.wait_for_tasks();
    let value = ui.get("Missing").accessibility.value.unwrap_or_default();
    assert!(value.contains("could not read") || value.contains("Missing") || !value.is_empty());
}

#[test]
fn model_view_is_labelled() {
    let mut ui = TestUi::new(|_| model_cube().orbit(true).alt("Cube"));
    assert_eq!(ui.get("Cube").accessibility.role, Role::Model);
}

#[test]
fn video_player_exposes_transport_controls() {
    let mut ui = TestUi::new(|_| video_player("missing-vide-clip.webm"));
    assert!(ui.exists("Play"));
    assert!(ui.exists("Pause"));
    assert!(ui.exists("Seek"));
    assert!(ui.exists("Mute"));
    assert!(ui.exists("Loop"));
    ui.click("Pause");
}

#[test]
fn model_projection_is_reported() {
    let mut ui = TestUi::new(|_| {
        model_cube()
            .projection(ModelProjection::Orthographic)
            .alt("Cube")
    });
    assert_eq!(
        ui.get("Cube").accessibility.value.as_deref(),
        Some("Orthographic")
    );
}

#[test]
fn sample_clip_opens_or_reports_failure() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets/clip.webm");
    let mut ui = TestUi::new(move |_| video(path).alt("Clip"));
    ui.wait_for_tasks();
    ui.advance(Duration::from_millis(50));
    let value = ui.get("Clip").accessibility.value.unwrap_or_default();
    assert!(
        matches!(
            value.as_str(),
            "Opening" | "Playing" | "Paused" | "Ended" | "Failed"
        ),
        "unexpected playback state {value}"
    );
}
