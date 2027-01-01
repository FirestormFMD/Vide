//! A table of 10,000 ledger entries with typed sorting, icons and filtering.
//!
//! Run with `cargo run --example data_table`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Ledger").window(options(), ledger).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Ledger").size(900, 620)
}

#[derive(Clone, PartialEq)]
struct Entry {
    id: u32,
    /// Days since the start of 2026.
    day: u32,
    category: usize,
    note: String,
    cents: i32,
    balance: i32,
}

const CATEGORIES: [(&str, u32); 5] = [
    ("Groceries", 0x4CAF7A),
    ("Travel", 0x4C8DDB),
    ("Salary", 0xD9A531),
    ("Utilities", 0x9B6BDB),
    ("Refunds", 0xD9695F),
];
const NOTES: [[&str; 2]; 5] = [
    ["Weekly shop", "Corner bakery"],
    ["Train pass", "Taxi to the airport"],
    ["Monthly pay", "Overtime"],
    [
        "Electricity and heating for the whole building, including the shared basement",
        "Water bill",
    ],
    ["Returned headphones", "Cancelled booking"],
];

fn sample(count: u32) -> Vec<Entry> {
    let mut seed = 7u32;
    let mut next = move |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) % n
    };
    let mut balance = 500_000;
    (0..count)
        .map(|id| {
            let category = next(5) as usize;
            let cents = if category == 2 || category == 4 {
                500 + next(60_000) as i32
            } else {
                -(150 + next(40_000) as i32)
            };
            balance += cents;
            if !(0..=2_000_000).contains(&balance) {
                balance = 500_000;
            }
            Entry {
                id,
                day: id * 365 / count,
                category,
                note: NOTES[category][next(2) as usize].to_owned(),
                cents,
                balance,
            }
        })
        .collect()
}

/// Writes cents as `-$1,234.56`.
fn money(cents: i32) -> String {
    let whole = (cents.unsigned_abs() / 100).to_string();
    let mut out = String::from(if cents < 0 { "-$" } else { "$" });
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    format!("{out}.{:02}", cents.unsigned_abs() % 100)
}

/// Writes a day of 2026 as `Mar 4`.
fn date(mut day: u32) -> String {
    const MONTHS: [(&str, u32); 12] = [
        ("Jan", 31),
        ("Feb", 28),
        ("Mar", 31),
        ("Apr", 30),
        ("May", 31),
        ("Jun", 30),
        ("Jul", 31),
        ("Aug", 31),
        ("Sep", 30),
        ("Oct", 31),
        ("Nov", 30),
        ("Dec", 31),
    ];
    for (name, len) in MONTHS {
        if day < len {
            return format!("{name} {}", day + 1);
        }
        day -= len;
    }
    "Dec 31".into()
}

fn icon() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icon.svg")
}

/// Builds the ledger. Vide calls this once.
pub fn ledger(cx: Cx) -> impl IntoElement {
    let all = cx.signal(sample(10_000));
    let filter = cx.signal(String::new());
    // ANCHOR: filter
    let rows = cx.memo(move || {
        let wanted = filter.get().to_lowercase();
        all.with(|all| {
            all.iter()
                .filter(|e| {
                    e.note.to_lowercase().contains(&wanted)
                        || CATEGORIES[e.category].0.to_lowercase().contains(&wanted)
                })
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    // ANCHOR_END: filter
    let selected = cx.signal(None::<u32>);
    let sort = cx.signal(Some(TableSort {
        column: 0,
        descending: true,
    }));

    let columns = vec![
        // ANCHOR: sort
        DataColumn::new("Date", |e: &Entry| date(e.day))
            .sort_by_key(|e| (e.day, e.id))
            .width(100.0),
        // ANCHOR_END: sort
        // ANCHOR: cell
        DataColumn::new("Category", |e: &Entry| CATEGORIES[e.category].0)
            .width(150.0)
            .cell(|e| {
                let (name, tint) = CATEGORIES[e.category];
                row()
                    .gap(8)
                    .align(Align::Center)
                    .child(image(icon()).size(16, 16).tint(Color::hex(tint)))
                    .child(text(name).truncate())
            }),
        // ANCHOR_END: cell
        DataColumn::new("Note", |e: &Entry| e.note.clone()),
        DataColumn::number("Amount", |e: &Entry| e.cents)
            .width(130.0)
            .cell(|e| {
                let color = if e.cents < 0 { 0xE06C62 } else { 0x3FAE74 };
                text(money(e.cents))
                    .tabular_numbers(true)
                    .truncate()
                    .color(Color::hex(color))
            }),
        // ANCHOR: number
        DataColumn::number("Balance", |e: &Entry| e.balance)
            .format(|e| money(e.balance))
            .width(150.0),
        // ANCHOR_END: number
    ];

    column()
        .fill()
        .padding(20)
        .gap(12)
        .child(
            row()
                .gap(16)
                .align(Align::Center)
                .child(text("Ledger").font_size(24).bold())
                .child(text_field(filter).placeholder("Filter entries").grow(1)),
        )
        .child(
            column().grow(1).child(
                // ANCHOR: table
                data_table(rows, columns)
                    .selection_by_key(|e| e.id, selected)
                    .sort(sort),
                // ANCHOR_END: table
            ),
        )
        .child(text(move || {
            let count = rows.with(Vec::len);
            match selected.get() {
                Some(id) => format!("{count} entries, entry {id} selected"),
                None => format!("{count} entries"),
            }
        }))
}
