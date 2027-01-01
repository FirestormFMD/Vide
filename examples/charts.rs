//! Charts with labelled axes, a legend and values under the pointer.
//!
//! Run with `cargo run --example charts`.

use vide::prelude::*;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn main() -> vide::Result<()> {
    App::new("Charts").window(options(), charts).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Charts").size(900, 640)
}

fn money(v: f32) -> String {
    let sign = if v < 0.0 { "-" } else { "" };
    let cents = (v.abs() * 100.0).round() as u64;
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{sign}${grouped}.{:02}", cents % 100)
}

fn short_money(v: f32) -> String {
    let sign = if v < 0.0 { "-" } else { "" };
    if v.abs() >= 1000.0 {
        format!("{sign}${}k", v.abs() / 1000.0)
    } else {
        format!("{sign}${}", v.abs())
    }
}

/// Builds the charts. Vide calls this once.
pub fn charts(cx: Cx) -> impl IntoElement {
    let this_year = vec![
        820.5, 1240.0, -460.25, 310.0, 1680.0, 2210.75, 1540.0, -180.0, 960.0, 1890.0, 2640.5,
        3120.0,
    ];
    let last_year = vec![
        400.0, 650.0, 520.0, -300.0, 780.0, 1100.0, 1320.0, 900.0, 700.0, 1250.0, 1600.0, 2100.0,
    ];
    let months: Vec<String> = MONTHS.iter().map(|m| m.to_string()).collect();
    let hovered = cx.signal(None::<usize>);

    // ANCHOR: axes
    let profit = line_chart(vec![
        ChartSeries::new("This year", this_year.clone()),
        ChartSeries::new("Last year", last_year),
    ])
    .label("Monthly profit")
    .labels(months)
    .format_value(money)
    .format_tick(short_money)
    .hovered(hovered)
    .focusable(true)
    .size(Length::Fill, 300);
    // ANCHOR_END: axes

    // ANCHOR: daily
    let daily: Vec<f32> = (0..365)
        .map(|d| {
            let season = 90 - ((d % 180) - 90i32).abs();
            let week = [0, 10, 15, 12, 5, -40, -50][d as usize % 7];
            (220 + season * 2 + week + (d * 7919) % 41 + d / 3) as f32
        })
        .collect();
    let visits = line_chart(vec![ChartSeries::new("Visits", daily)])
        .label("Daily visits")
        .format_label(|day| format!("Day {}", day + 1))
        .include_zero(true)
        .size(Length::Fill, 200);
    // ANCHOR_END: daily

    let share = pie_chart(ChartSeries::new("Orders", vec![540.0, 310.0, 150.0]))
        .label("Orders by channel")
        .labels(vec!["Web".into(), "Store".into(), "Phone".into()])
        .size(300, 200);

    column()
        .fill()
        .padding(20)
        .gap(12)
        .child(
            row()
                .gap(8)
                .align(Align::Center)
                .child(text("Profit").font_size(22).bold())
                .child(spacer())
                .child(button("Light").on_click(|_| {
                    Cx::current().set_theme_preference(ThemePreference::Light);
                }))
                .child(button("Dark").on_click(|_| {
                    Cx::current().set_theme_preference(ThemePreference::Dark);
                })),
        )
        .child(profit)
        .child(text(move || match hovered.get() {
            Some(i) => format!("{}: {}", MONTHS[i], money(this_year[i])),
            None => "Point at the chart to read exact values.".to_owned(),
        }))
        .child(row().gap(12).child(visits).child(share))
}
