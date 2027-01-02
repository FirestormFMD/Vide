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

#[allow(dead_code)]
#[path = "animation.rs"]
mod animation;
#[allow(dead_code)]
#[path = "browser.rs"]
mod browser;
#[allow(dead_code)]
#[path = "charts.rs"]
mod charts;
#[allow(dead_code)]
#[path = "chrome.rs"]
mod chrome;
#[allow(dead_code)]
#[path = "counter.rs"]
mod counter;
#[allow(dead_code)]
#[path = "custom_widget.rs"]
mod custom_widget;
#[allow(dead_code)]
#[path = "dashboard.rs"]
mod dashboard;
#[allow(dead_code)]
#[path = "data_table.rs"]
mod data_table;
#[allow(dead_code)]
#[path = "effects.rs"]
mod effects;
#[allow(dead_code)]
#[path = "gallery.rs"]
mod gallery;
#[allow(dead_code)]
#[path = "images.rs"]
mod images;
#[allow(dead_code)]
#[path = "layout.rs"]
mod layout;
#[allow(dead_code)]
#[path = "line_accent.rs"]
mod line_accent;
#[allow(dead_code)]
#[path = "media_browser.rs"]
mod media_browser;
#[allow(dead_code)]
#[path = "model_browser.rs"]
mod model_browser;
#[allow(dead_code)]
#[path = "settings.rs"]
mod settings;
#[allow(dead_code)]
#[path = "studio.rs"]
mod studio;
#[allow(dead_code)]
#[path = "task_list.rs"]
mod task_list;
#[allow(dead_code)]
#[path = "themes.rs"]
mod themes;
#[allow(dead_code)]
#[path = "video.rs"]
mod video;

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

fn book_image(name: &str) -> String {
    format!(
        "{}/../docs/book/src/images/{name}.png",
        env!("CARGO_MANIFEST_DIR")
    )
}

// ANCHOR: test
#[test]
fn counter_example_works() {
    let mut ui = vide::test::window(&counter::options(), counter::counter);
    assert!(ui.get("Reset").state.disabled);
    ui.click("+1");
    ui.click("+1");
    ui.key(Key::Down);
    assert!(ui.exists("Count: 1"));
    ui.click("Reset");
    assert!(ui.exists("Count: 0"));
}
// ANCHOR_END: test

#[test]
fn task_list_example_works() {
    let mut ui = vide::test::window(&task_list::options(), task_list::tasks);
    assert!(ui.exists("2 remaining"));
    let done = ui.by_id("toggle-1");
    ui.click_on(&done);
    assert!(ui.exists("1 remaining"));
    ui.shortcut(Shortcut::primary('n'));
    assert_eq!(ui.all(Role::ListItem).len(), 4);
    ui.click("Clear done");
    for id in ["remove-2", "remove-3"] {
        let b = ui.by_id(id);
        ui.click_on(&b);
    }
    assert!(ui.exists("All clear"));
}

#[test]
fn custom_widget_example_works() {
    let mut ui = vide::test::window(&custom_widget::options(), custom_widget::mixer);
    let slider = ui.by_role(Role::Slider, "Volume");
    let b = slider.bounds;
    ui.drag(b.center(), (b.right() + 50.0, b.center().y));
    assert!(ui.exists("100%"));
    ui.key(Key::Left);
    assert!(ui.exists("95%"));
    ui.click("Lock mute");
    assert!(ui.get("Mute").state.disabled);
    ui.click("Analyze");
    ui.wait_for_tasks();
    assert!(
        ui.by_id("status")
            .accessibility
            .label
            .starts_with("Peak level")
    );
    ui.advance(std::time::Duration::from_secs(3));
    assert!(ui.exists("Ready"));
}

#[test]
fn animation_example_works() {
    let mut ui = vide::test::window(&animation::options(), animation::animation);
    assert!(ui.exists("Toggle width"));
    ui.click("Toggle width");
    ui.advance(std::time::Duration::from_millis(250));
    let card = ui.by_id("card").bounds.width;
    assert!(card > 300.0, "card width after the tween was {card}");
    ui.click("Hide panel");
    ui.advance(std::time::Duration::from_millis(200));
    assert!(!ui.exists("This panel fades in and out."));
    ui.click("Pulse");
    ui.advance(std::time::Duration::from_millis(800));
    assert!(ui.exists("Pulse finished"));
}

#[test]
fn themes_example_switches_theme() {
    let mut ui = vide::test::window(&themes::options(), themes::themes);
    assert!(ui.exists("Themes"));
    ui.click("OLED");
    assert_eq!(ui.ui().theme(), vide::Theme::oled());
    ui.click("Win 7");
    assert_eq!(ui.ui().theme(), vide::Theme::windows_7());
    ui.click("Win XP");
    assert_eq!(ui.ui().theme(), vide::Theme::windows_xp());
    ui.click("Pixel");
    assert_eq!(ui.ui().theme(), vide::Theme::pixel());
    ui.click("Light");
    assert_eq!(ui.ui().theme(), vide::Theme::light());
    ui.click("Dark");
    assert_eq!(ui.ui().theme(), vide::Theme::dark());
}

#[test]
fn chrome_example_exposes_window_buttons() {
    let mut ui = vide::test::window(&chrome::options(), chrome::chrome);
    assert!(ui.exists("Chrome"));
    assert!(ui.exists("Minimize"));
    assert!(ui.exists("Maximize"));
    assert!(ui.exists("Close"));
    ui.click("Maximize");
    assert_eq!(
        ui.ui().take_window_command(),
        Some(vide::WindowCommand::ToggleMaximize)
    );
}

#[test]
fn chrome_example_offers_shadow_choices() {
    assert_eq!(chrome::shadow(""), Some(WindowShadow::default()));
    assert_eq!(chrome::shadow("flat"), None);
    assert_eq!(chrome::shadow("glow").unwrap().offset, Point::ZERO);
}

#[test]
fn window_shadow_screenshot() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let mut ui = vide::test::window(&chrome::options(), |cx| {
        vide::chrome_shell(chrome::chrome(cx))
    });
    let state = ui.ui().chrome().with_shadow(chrome::shadow(""));
    ui.ui().set_chrome(state);
    // Stand in for the desktop behind the window.
    let mut list = ui.display_list().clone();
    list.set_background(Color::hex(0xDDE3E8));
    let image = harness.capture(&list, PhysicalSize::new(640, 420)).unwrap();
    assert_matches_reference(&image, book_image("window_shadow"), Tolerance::default());
    harness.finish();
}

#[test]
fn studio_example_opens_menus_and_panels() {
    let mut ui = vide::test::window(&studio::options(), studio::studio);
    assert!(ui.exists("Vide Studio"));
    assert!(ui.exists("Minimize"));
    assert!(ui.exists("Maximize"));
    assert!(ui.exists("Close"));
    assert!(ui.exists("Vide Studio · fake data only"));
    ui.click("File");
    let _ = ui.by_role(Role::MenuItem, "New project");
    ui.key(Key::Escape);
    ui.click("File");
    let new_project = ui.by_role(Role::MenuItem, "New project");
    ui.click_on(&new_project);
    ui.click("Search");
    ui.type_text("basalt");
    assert!(ui.exists("Basalt"));
    assert!(!ui.exists("Aurora"));
    ui.click("Inspector");
    assert!(ui.exists("Document"));
    ui.click("Help");
    let about = ui.by_role(Role::MenuItem, "About Vide Studio");
    ui.click_on(&about);
    assert!(ui.exists("A sample desktop shell built with Vide."));
    ui.key(Key::Escape);
    assert!(!ui.exists("A sample desktop shell built with Vide."));
}

#[test]
fn effects_example_switches_classic_themes() {
    let mut ui = vide::test::window(&effects::options(), effects::effects);
    assert!(ui.exists("Visual effects"));
    ui.click("Win 7");
    assert_eq!(ui.ui().theme(), vide::Theme::windows_7());
}

#[test]
fn images_example_loads_named_pictures() {
    let mut ui = vide::test::window(&images::options(), images::images);
    ui.wait_for_tasks();
    assert_eq!(ui.get("Checker").accessibility.role, Role::Image);
    assert_eq!(ui.get("Icon").accessibility.role, Role::Image);
}

#[test]
fn model_browser_switches_projection() {
    let mut ui = vide::test::window(&model_browser::options(), model_browser::models);
    assert_eq!(
        ui.get("Perspective cube").accessibility.value.as_deref(),
        Some("Perspective")
    );
    ui.click("Orthographic");
    assert_eq!(
        ui.get("Orthographic cube").accessibility.value.as_deref(),
        Some("Orthographic")
    );
    ui.click("Front");
    assert!(ui.exists("Orthographic cube"));
}

#[test]
fn video_example_has_transport_controls() {
    let mut ui = vide::test::window(&video::options(), video::video_demo);
    assert!(ui.exists("Play"));
    assert!(ui.exists("Pause"));
}

#[test]
fn data_table_example_sorts_and_selects() {
    let mut ui = vide::test::window(&data_table::options(), data_table::ledger);
    assert!(ui.exists("10000 entries"));
    ui.click("Amount");
    assert!(ui.exists("Amount ↑"));
    let row = ui.all(Role::TableRow)[1].clone();
    ui.click_on(&row);
    assert!(
        ui.labels(Role::Label)
            .iter()
            .any(|l| l.ends_with("selected"))
    );
}

#[test]
fn line_accent_example_toggles_the_color() {
    let mut ui = vide::test::window(&line_accent::options(), line_accent::line_accent);
    assert_eq!(ui.ui().theme().colors.indicator(), Color::hex(0xA78401));
    ui.click("Use a separate line accent");
    assert_eq!(ui.ui().theme().colors.indicator(), Color::hex(0xFFCB00));
}

#[test]
fn gallery_example_switches_tabs() {
    let mut ui = vide::test::window(&gallery::options(), gallery::gallery);
    assert!(ui.exists("Wi-Fi"));
    ui.click("Images");
    assert!(ui.exists("Gallery checker"));
    ui.click("Models");
    assert!(ui.exists("Gallery cube"));
    ui.click("Themes");
    ui.click("OLED");
    assert_eq!(ui.ui().theme(), vide::Theme::oled());
}

#[test]
fn dashboard_example_shows_table_and_charts() {
    let mut ui = vide::test::window(&dashboard::options(), dashboard::dashboard);
    assert!(ui.exists("Dashboard"));
    assert!(ui.exists("Ada"));
    assert!(ui.exists("Line chart"));
    assert!(ui.exists("January 2027"));
    ui.click("Name");
    assert!(ui.exists("Grace"));
}

#[test]
fn charts_example_reads_values_and_switches_theme() {
    let mut ui = vide::test::window(&charts::options(), charts::charts);
    ui.hover("Monthly profit");
    let chart = ui.by_role(Role::Chart, "Monthly profit");
    assert!(chart.accessibility.value.unwrap().contains("This year: $"));
    ui.click("Light");
    assert_eq!(ui.ui().theme().scheme, vide::ColorScheme::Light);
}

#[test]
fn charts_screenshot_matches_example() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let mut ui = vide::test::window(&charts::options(), charts::charts);
    let chart = ui.by_role(Role::Chart, "Monthly profit");
    ui.click_on(&chart);
    let image = ui.screenshot(&harness).unwrap();
    assert_matches_reference(&image, book_image("charts"), Tolerance::default());
    harness.finish();
}

#[test]
fn browser_example_loads_the_sample_page() {
    let mut ui = vide::test::window(&browser::options(), browser::browser_page);
    ui.wait_for_tasks();
    assert!(ui.exists("Address"));
    assert!(ui.exists("Sample page"));
}

#[test]
fn media_browser_example_opens_each_item() {
    let mut ui = vide::test::window(&media_browser::options(), media_browser::media_browser);
    ui.wait_for_tasks();
    assert!(ui.exists("Checker"));
    ui.click("Icon");
    assert!(ui.exists("Icon"));
    ui.click("Cube");
    assert!(ui.exists("Cube"));
    ui.click("Clip");
    assert!(ui.exists("Play"));
}

#[test]
fn settings_example_adapts_to_width() {
    let mut ui = vide::test::window(&settings::options(), settings::settings);
    assert!(ui.exists("General"));
    ui.resize(480.0, 520.0);
    assert!(ui.exists("Display name"));
    ui.click("Appearance");
    assert!(ui.exists("Mute interface sounds"));
    ui.click("Light");
    assert_eq!(ui.ui().theme().scheme, vide::ColorScheme::Light);
    ui.resize(960.0, 520.0);
    assert!(ui.exists("General"));
    ui.key(Key::Tab);
}

#[test]
fn widget_screenshots_match_examples() {
    let Some(harness) = ScreenshotHarness::new_or_skip() else {
        return;
    };
    let mut counter = vide::test::window(&counter::options(), counter::counter);
    counter.click("+1");
    counter.key(Key::Tab);
    let shots = [
        ("counter", counter),
        (
            "task_list",
            vide::test::window(&task_list::options(), task_list::tasks),
        ),
        (
            "layout",
            vide::test::window(&layout::options(), layout::layout),
        ),
        (
            "custom_widget",
            vide::test::window(&custom_widget::options(), custom_widget::mixer),
        ),
        (
            "settings",
            vide::test::window(&settings::options(), settings::settings),
        ),
        (
            "animation",
            vide::test::window(&animation::options(), animation::animation),
        ),
        (
            "themes",
            vide::test::window(&themes::options(), themes::themes),
        ),
        (
            "chrome",
            vide::test::window(&chrome::options(), chrome::chrome),
        ),
        (
            "effects",
            vide::test::window(&effects::options(), effects::effects),
        ),
        (
            "studio",
            vide::test::window(&studio::options(), studio::studio),
        ),
        (
            "images",
            vide::test::window(&images::options(), images::images),
        ),
        (
            "model_browser",
            vide::test::window(&model_browser::options(), model_browser::models),
        ),
        (
            "video",
            // Decoders differ between platforms and deliver frames on their own
            // schedule, so the screenshot uses a fixed frame.
            vide::test::window(&video::options(), |cx| {
                video::video_demo_with(cx, FixedBackend::handle())
            }),
        ),
        (
            "gallery",
            vide::test::window(&gallery::options(), gallery::gallery),
        ),
        (
            "media_browser",
            vide::test::window(&media_browser::options(), media_browser::media_browser),
        ),
    ];
    let mut compact = vide::test::window(&settings::options(), settings::settings);
    compact.resize(420.0, 520.0);
    let image = compact.screenshot(&harness).unwrap();
    assert_matches_reference(&image, book_image("settings_compact"), Tolerance::default());
    for (name, mut ui) in shots {
        ui.wait_for_tasks();
        let image = ui.screenshot(&harness).unwrap();
        assert_matches_reference(&image, book_image(name), Tolerance::default());
    }
    harness.finish();
}

/// A backend that shows one fixed frame per position.
struct FixedBackend {
    state: vide::PlaybackState,
    position: std::time::Duration,
}

impl FixedBackend {
    fn handle() -> vide::VideoPlayerHandle {
        vide::VideoPlayerHandle::with_backend(Self {
            state: vide::PlaybackState::Idle,
            position: std::time::Duration::ZERO,
        })
    }
}

impl vide::VideoBackend for FixedBackend {
    fn open(&mut self, _: &std::path::Path) -> Result<(), vide::VideoError> {
        self.state = vide::PlaybackState::Paused;
        Ok(())
    }
    fn play(&mut self) {
        self.state = vide::PlaybackState::Playing;
    }
    fn pause(&mut self) {
        self.state = vide::PlaybackState::Paused;
    }
    fn seek(&mut self, position: std::time::Duration) -> Result<(), vide::VideoError> {
        self.position = position;
        Ok(())
    }
    fn set_volume(&mut self, _: f32) {}
    fn set_muted(&mut self, _: bool) {}
    fn set_rate(&mut self, _: f32) {}
    fn set_looping(&mut self, _: bool) {}
    fn position(&self) -> std::time::Duration {
        self.position
    }
    fn duration(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::from_secs(2))
    }
    fn state(&self) -> vide::PlaybackState {
        self.state
    }
    fn current_frame(&mut self) -> Option<vide::VideoFrameData> {
        let (size, luma) = {
            let frame =
                vide_test::Image::from_png(include_bytes!("reference/video_frame.png")).unwrap();
            (frame.size(), frame.pixels().to_vec())
        };
        Some(vide::VideoFrameData {
            size,
            pts: self.position,
            luma,
            chroma: None,
            limited_range: false,
            bt709: true,
        })
    }
    fn close(&mut self) {
        self.state = vide::PlaybackState::Idle;
    }
}
