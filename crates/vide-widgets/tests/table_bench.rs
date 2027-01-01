//! Timing for large tables. Run with
//! `cargo test -p vide-widgets --test table_bench -- --ignored --nocapture`.
//! Set `TABLE_ROWS=1000,5000` to choose other row counts.

use std::time::Instant;

use vide_test::TestUi;
use vide_widgets::{TableColumn, table};

fn data(n: usize) -> Vec<Vec<String>> {
    (0..n)
        .map(|i| {
            let mixed = (i * 7919) % n.max(1);
            vec![
                format!("Item {mixed}"),
                (mixed * 3).to_string(),
                format!("Group {}", mixed % 50),
                (mixed % 977).to_string(),
                format!("Note {}", mixed % 1000),
            ]
        })
        .collect()
}

fn measure(n: usize) {
    let rows = data(n);
    let start = Instant::now();
    let mut ui = TestUi::with_size(900.0, 620.0, |cx| {
        let rows = cx.signal(rows);
        let selected = cx.signal(None);
        let columns = ["Name", "Count", "Group", "Price", "Note"]
            .into_iter()
            .map(TableColumn::new)
            .collect();
        table(rows, columns, selected)
    });
    let open = start.elapsed();
    let start = Instant::now();
    ui.click_at((40.0, 15.0));
    let sort_text = start.elapsed();
    let start = Instant::now();
    ui.click_at((220.0, 15.0));
    let sort_number = start.elapsed();
    ui.click_at((40.0, 100.0));
    let start = Instant::now();
    for _ in 0..20 {
        ui.scroll((0.0, 60.0));
    }
    let scroll = start.elapsed() / 20;
    println!(
        "{n} rows: open {open:?}, sort text {sort_text:?}, sort number {sort_number:?}, scroll step {scroll:?}"
    );
}

#[test]
#[ignore = "timing run"]
fn table_timings() {
    measure(100);
    let counts = std::env::var("TABLE_ROWS").unwrap_or_else(|_| "10000,250000".into());
    for n in counts.split(',').filter_map(|n| n.parse().ok()) {
        measure(n);
    }
}
