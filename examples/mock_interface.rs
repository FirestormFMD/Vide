//! A static mock of a small dashboard that combines shapes, images and text.
//!
//! Run with `cargo run --example mock_interface`.

// ANCHOR: all
use vide::PhysicalSize;
use vide::prelude::*;

const BACKGROUND: Color = Color::hex(0x10161A);
const SURFACE: Color = Color::hex(0x182026);
const RAISED: Color = Color::hex(0x212C33);
const LINE: Color = Color::rgba(255, 255, 255, 20);
const MUTED: Color = Color::hex(0x93A3AE);
const ACCENT: Color = Color::hex(0x19C8BC);

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Studio")
        .size(720, 484)
        .min_size(640, 484)
        .background(BACKGROUND)
}

fn label(size: f32, weight: u16, color: Color) -> TextStyle {
    TextStyle::new().size(size).weight(weight).color(color)
}

/// Generates a small landscape thumbnail.
fn thumbnail(seed: u32) -> Texture {
    let (w, h) = (96u32, 64u32);
    let palettes: [([u8; 3], [u8; 3], [u8; 3]); 3] = [
        ([250, 170, 110], [120, 80, 160], [60, 40, 90]),
        ([130, 210, 230], [40, 110, 170], [20, 70, 80]),
        ([200, 235, 170], [70, 150, 120], [30, 80, 60]),
    ];
    let (low, high, hill) = palettes[seed as usize % 3];
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let ridge = 40.0 + 8.0 * (fx * 0.07 + seed as f32 * 2.0).sin();
            let (sx, sy) = (fx - 28.0 - seed as f32 * 18.0, fy - 22.0);
            let rgb: [u8; 3] = if fy > ridge {
                hill
            } else if sx * sx + sy * sy < 64.0 {
                [255, 244, 220]
            } else {
                let t = fy / h as f32;
                std::array::from_fn(|i| {
                    (f32::from(high[i]) * (1.0 - t) + f32::from(low[i]) * t) as u8
                })
            };
            pixels.extend([rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    Texture::from_rgba8(PhysicalSize::new(w, h), &pixels).expect("valid texture")
}

fn card(canvas: &mut Canvas, rect: Rect) {
    canvas.shadow(
        Shadow::new(rect, Color::BLACK.with_alpha(0.35))
            .radius(12.0)
            .offset(0.0, 6.0)
            .blur(18.0),
    );
    canvas.quad(Quad::new(rect, SURFACE).radius(12.0).border(1.0, LINE));
}

fn sidebar(canvas: &mut Canvas, height: f32) {
    canvas.fill_rect(Rect::new(0.0, 0.0, 176.0, height), Color::hex(0x0C1114));
    canvas.fill_rect(Rect::new(175.0, 0.0, 1.0, height), LINE);

    let logo = Gradient::linear(135.0, ACCENT, Color::hex(0x6C63FF));
    canvas.quad(Quad::new(Rect::new(20.0, 22.0, 24.0, 24.0), logo).radius(7.0));
    canvas.text("Studio", (54.0, 23.0), &label(16.0, 650, Color::WHITE));

    for (i, item) in ["Overview", "Projects", "Library", "Settings"]
        .iter()
        .enumerate()
    {
        let row = Rect::new(12.0, 76.0 + i as f32 * 38.0, 152.0, 32.0);
        let active = i == 0;
        if active {
            canvas.quad(Quad::new(row, ACCENT.with_alpha(0.14)).radius(8.0));
        }
        let color = if active { ACCENT } else { MUTED };
        canvas.quad(Quad::new(Rect::new(24.0, row.y + 11.0, 10.0, 10.0), color).radius(3.0));
        canvas.text(
            item,
            (44.0, row.y + 6.0),
            &label(14.0, if active { 600 } else { 450 }, color),
        );
    }

    let avatar = Rect::new(20.0, height - 52.0, 32.0, 32.0);
    canvas.quad(Quad::new(avatar, Color::hex(0xE0607E)).radius(16.0));
    canvas.text_centered("AK", avatar, &label(12.0, 700, Color::WHITE));
    canvas.text(
        "Alex Kim",
        (62.0, height - 53.0),
        &label(13.0, 550, Color::WHITE),
    );
    canvas.text("Designer", (62.0, height - 36.0), &label(12.0, 400, MUTED));
}

/// Draws the contents of the example window.
pub fn draw(canvas: &mut Canvas) {
    let Size { width, height } = canvas.size();
    sidebar(canvas, height);

    let left = 204.0;
    let inner = width - left - 28.0;

    canvas.text("Overview", (left, 24.0), &label(24.0, 700, Color::WHITE));
    canvas.text(
        "Here is what changed this week.",
        (left, 58.0),
        &label(14.0, 400, MUTED),
    );

    let button = Rect::new(width - 28.0 - 120.0, 30.0, 120.0, 36.0);
    canvas.shadow(
        Shadow::new(button, ACCENT.with_alpha(0.3))
            .radius(9.0)
            .blur(14.0),
    );
    let fill = Gradient::linear(180.0, Color::hex(0x2EE0D2), Color::hex(0x0FA89E));
    canvas.quad(Quad::new(button, fill).radius(9.0));
    canvas.text_centered(
        "New project",
        button,
        &label(14.0, 600, Color::hex(0x06201E)),
    );

    // Statistic cards.
    let gap = 16.0;
    let card_width = (inner - gap) / 2.0;
    let stats = [
        ("Storage used", "68%", 0.68),
        ("Tasks done", "24 / 30", 0.8),
    ];
    for (i, (name, value, progress)) in stats.into_iter().enumerate() {
        let rect = Rect::new(
            left + i as f32 * (card_width + gap),
            100.0,
            card_width,
            112.0,
        );
        card(canvas, rect);
        canvas.text(
            name,
            (rect.x + 18.0, rect.y + 16.0),
            &label(13.0, 500, MUTED),
        );
        canvas.text(
            value,
            (rect.x + 18.0, rect.y + 38.0),
            &label(26.0, 700, Color::WHITE),
        );
        let track = Rect::new(rect.x + 18.0, rect.y + 86.0, rect.width - 36.0, 8.0);
        canvas.quad(Quad::new(track, RAISED).radius(4.0));
        let bar = Gradient::linear(90.0, ACCENT, Color::hex(0x6C63FF));
        canvas.quad(
            Quad::new(
                Rect {
                    width: track.width * progress,
                    ..track
                },
                bar,
            )
            .radius(4.0),
        );
    }

    // A list whose rows are clipped to the card's rounded corners.
    canvas.text(
        "Recent projects",
        (left, 234.0),
        &label(16.0, 600, Color::WHITE),
    );
    let list = Rect::new(left, 268.0, inner, height - 268.0 - 24.0);
    card(canvas, list);
    let projects = [
        ("Coastal identity refresh", "Updated 2 hours ago"),
        (
            "Harbor festival posters, flyers and social banners",
            "Updated yesterday",
        ),
        ("Orchard packaging", "Updated 3 days ago"),
    ];
    canvas.clip(list.inset(1.0), 11.0, |canvas| {
        for (i, (name, when)) in projects.into_iter().enumerate() {
            let row = Rect::new(list.x, list.y + i as f32 * 64.0, list.width, 64.0);
            if i == 0 {
                canvas.fill_rect(row, Color::WHITE.with_alpha(0.04));
            } else {
                canvas.fill_rect(Rect::new(row.x, row.y, row.width, 1.0), LINE);
            }
            let image = Rect::new(row.x + 14.0, row.y + 12.0, 60.0, 40.0);
            canvas.image_with(ImageDraw::new(&thumbnail(i as u32), image).radius(6.0));

            let text_x = image.right() + 14.0;
            let one_line = TextOptions::new()
                .max_width(row.right() - text_x - 110.0)
                .max_lines(1);
            canvas.text_with(
                name,
                (text_x, row.y + 13.0),
                &label(14.0, 550, Color::WHITE),
                &one_line,
            );
            canvas.text(when, (text_x, row.y + 33.0), &label(12.0, 400, MUTED));

            let (status, tint) = if i == 2 {
                ("Done", Color::hex(0x7BD88F))
            } else {
                ("Active", ACCENT)
            };
            let pill = Rect::new(row.right() - 84.0, row.y + 20.0, 68.0, 24.0);
            canvas.quad(Quad::new(pill, tint.with_alpha(0.15)).radius(12.0));
            canvas.text_centered(status, pill, &label(12.0, 600, tint));
        }
    });
}

fn main() -> vide::Result<()> {
    App::new("Studio").canvas_window(options(), draw).run()
}
// ANCHOR_END: all
