//! Text layout and glyph caching with bundled and test fonts.

use vide_scene::{Color, DisplayList, DrawCommand, GlyphRun, TextureFormat};
use vide_text::{
    BUNDLED_FONT, FontError, FontFamily, RichText, TextAlign, TextLayout, TextOptions, TextStyle,
    TextSystem,
};

const LOREM: &str = "The quick brown fox jumps over the lazy dog and keeps running far away";

fn system() -> TextSystem {
    TextSystem::without_system_fonts()
}

fn runs(text: &mut TextSystem, layout: &TextLayout) -> Vec<GlyphRun> {
    let mut list = DisplayList::default();
    list.set_scale(layout.scale());
    text.draw(layout, (0.0, 0.0), &mut list);
    list.commands()
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Glyphs(g) => Some(g.clone()),
            _ => None,
        })
        .collect()
}

fn ink(runs: &[GlyphRun]) -> u64 {
    let mut total = 0;
    for run in runs {
        let stride = run.atlas.size().width as usize;
        run.atlas.with_pixels(|px| {
            for g in &run.glyphs {
                for y in g.source.y..g.source.y + g.source.height {
                    for x in g.source.x..g.source.x + g.source.width {
                        total += u64::from(px[y as usize * stride + x as usize]);
                    }
                }
            }
        });
    }
    total
}

#[test]
fn measures_and_wraps() {
    let mut t = system();
    let style = TextStyle::new().size(20.0).line_height(1.5);
    let one = t.layout(LOREM, &style, &TextOptions::new(), 1.0);
    assert_eq!(one.lines().len(), 1);
    assert!((one.size().height - 30.0).abs() < 0.5);
    let many = t.layout(LOREM, &style, &TextOptions::new().max_width(150.0), 1.0);
    assert!(many.lines().len() > 2);
    assert!(many.size().width <= 150.5);
    assert_eq!(many.lines().last().unwrap().range.end, LOREM.len());
}

#[test]
fn logical_size_is_independent_of_scale() {
    let mut t = system();
    let style = TextStyle::new();
    let a = t.layout(LOREM, &style, &TextOptions::new(), 1.0);
    let b = t.layout(LOREM, &style, &TextOptions::new(), 2.0);
    assert!((a.size().width - b.size().width).abs() < 1.0);
    let (ra, rb) = (runs(&mut t, &a), runs(&mut t, &b));
    let ratio = ink(&rb) as f64 / ink(&ra) as f64;
    assert!((3.0..5.5).contains(&ratio), "{ratio}");
}

#[test]
fn weight_and_italic_change_glyphs() {
    let mut t = system();
    let o = TextOptions::new();
    let regular = t.layout("llll", &TextStyle::new().size(40.0), &o, 1.0);
    let bold = t.layout("llll", &TextStyle::new().size(40.0).bold(), &o, 1.0);
    let italic = t.layout("llll", &TextStyle::new().size(40.0).italic(true), &o, 1.0);
    let (r, b, i) = (
        runs(&mut t, &regular),
        runs(&mut t, &bold),
        runs(&mut t, &italic),
    );
    assert!(ink(&b) > ink(&r) * 5 / 4);
    let g = i[0].glyphs[0];
    assert!(g.source.width > r[0].glyphs[0].source.width + 3);
    // The top of an italic stem leans to the right.
    let stride = i[0].atlas.size().width;
    let first_ink = |row: u32| {
        i[0].atlas.with_pixels(|px| {
            (0..g.source.width)
                .find(|x| px[((g.source.y + row) * stride + g.source.x + x) as usize] > 128)
                .unwrap()
        })
    };
    assert!(first_ink(2) > first_ink(g.source.height - 3));
}

#[test]
fn aligns_lines() {
    let mut t = system();
    let s = TextStyle::new();
    let mut x = |align| {
        t.layout(
            "Hi",
            &s,
            &TextOptions::new().max_width(200.0).align(align),
            1.0,
        )
        .lines()[0]
            .bounds
    };
    assert_eq!(x(TextAlign::Start).x, 0.0);
    assert!((x(TextAlign::Center).center().x - 100.0).abs() < 1.0);
    assert!((x(TextAlign::End).right() - 200.0).abs() < 1.0);
}

#[test]
fn truncates_with_ellipsis() {
    let mut t = system();
    let s = TextStyle::new();
    for limit in [1, 2] {
        let o = TextOptions::new().max_width(120.0).max_lines(limit);
        let l = t.layout(LOREM, &s, &o, 1.0);
        assert!(l.is_truncated());
        assert_eq!(l.lines().len(), limit);
        assert!(l.size().width <= 120.5 && l.size().width > 90.0);
    }
    let short = t.layout(
        "Hi",
        &s,
        &TextOptions::new().max_width(120.0).max_lines(1),
        1.0,
    );
    assert!(!short.is_truncated());
    let rich = RichText::new()
        .span("Hello ", s.clone())
        .span(LOREM, s.bold());
    let l = t.layout_rich(
        &rich,
        &TextOptions::new().max_width(100.0).max_lines(1),
        1.0,
    );
    assert!(l.is_truncated() && l.lines().len() == 1);
}

#[test]
fn rich_text_keeps_colors_and_decorations() {
    let mut t = system();
    let red = Color::rgb(255, 0, 0);
    let rich = RichText::new()
        .span("one ", TextStyle::new())
        .span("two", TextStyle::new().color(red).underline(true));
    let l = t.layout_rich(&rich, &TextOptions::new(), 1.0);
    let r = runs(&mut t, &l);
    assert!(r.iter().any(|r| r.color == Color::WHITE));
    assert!(r.iter().any(|r| r.color == red));
    let mut list = DisplayList::default();
    t.draw(&l, (0.0, 0.0), &mut list);
    assert!(
        list.commands()
            .iter()
            .any(|c| matches!(c, DrawCommand::Quad(_)))
    );
}

#[test]
fn caches_glyphs_and_grows_the_atlas() {
    let mut t = system();
    let l = t.layout("cache me", &TextStyle::new(), &TextOptions::new(), 1.0);
    let first = runs(&mut t, &l);
    let count = t.cached_glyphs();
    assert_eq!(runs(&mut t, &l), first);
    assert_eq!(t.cached_glyphs(), count);

    let before = t.atlas_size();
    let big = t.layout(
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        &TextStyle::new().size(160.0),
        &TextOptions::new(),
        1.0,
    );
    runs(&mut t, &big);
    assert!(t.atlas_size() > before);
    assert_eq!(ink(&runs(&mut t, &l)), ink(&first));
    t.clear_cache();
    assert_eq!(t.cached_glyphs(), 0);
}

#[test]
fn loads_fonts_and_renders_color_emoji() {
    let mut t = system();
    assert!(t.has_family(BUNDLED_FONT));
    assert_eq!(t.add_font(b"not a font".to_vec()), Err(FontError::Invalid));
    assert!(matches!(
        t.add_font_file("/no/such/font.ttf"),
        Err(FontError::Io { .. })
    ));
    for font in [
        &include_bytes!("fonts/NotoColorEmoji-Subset.ttf")[..],
        &include_bytes!("fonts/NotoColorEmoji-CBTF-Subset.ttf")[..],
    ] {
        let family = t.add_font(font).unwrap().remove(0);
        let style = TextStyle::new()
            .family(FontFamily::named(family))
            .size(32.0);
        let l = t.layout("🎉", &style, &TextOptions::new(), 1.0);
        let r = runs(&mut t, &l);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].atlas.format(), TextureFormat::Rgba8);
        let g = r[0].glyphs[0];
        assert!(g.source.width > 20 && g.source.height > 20, "{g:?}");
        assert!(g.y >= -4 && g.y + (g.source.height as i32) <= 50, "{g:?}");
    }
}

#[test]
fn shapes_right_to_left_text() {
    let mut t = system();
    t.add_font(&include_bytes!("fonts/NotoKufiArabic-Regular.otf")[..])
        .unwrap();
    let l = t.layout(
        "اللغة العربية",
        &TextStyle::new(),
        &TextOptions::new().max_width(300.0),
        1.0,
    );
    assert!(l.is_rtl());
    assert!(
        (l.lines()[0].bounds.right() - 300.0).abs() < 1.0,
        "{:?}",
        l.lines()
    );
    assert!(!runs(&mut t, &l).is_empty());
}

#[test]
fn tolerates_odd_input() {
    let mut t = system();
    let o = TextOptions::new().max_width(f32::NAN).max_lines(0);
    let s = TextStyle::new()
        .size(f32::NAN)
        .line_height(-3.0)
        .letter_spacing(f32::INFINITY);
    for text in ["", " ", "\n\n", "tab\there", "\u{10FFFF}"] {
        let l = t.layout(text, &s, &o, 0.0);
        runs(&mut t, &l);
    }
    let l = t.layout_rich(&RichText::new(), &o, 1.0);
    runs(&mut t, &l);
    let l = t.layout(
        "W",
        &TextStyle::new().size(1e9),
        &TextOptions::new().max_width(0.0).max_lines(1),
        2.0,
    );
    runs(&mut t, &l);
    let mut other = system();
    assert!(runs(&mut other, &l).is_empty());
}

#[test]
fn system_fonts_can_be_loaded() {
    let mut t = TextSystem::new();
    let l = t.layout(
        "mono",
        &TextStyle::new().family(FontFamily::Monospace),
        &TextOptions::new(),
        1.0,
    );
    assert!(l.size().width > 0.0);
}
