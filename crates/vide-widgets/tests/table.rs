//! Tests for `table` and `data_table`.

use std::cell::Cell;

use vide_core::{Key, Role, Signal};
use vide_test::TestUi;
use vide_text::TextAlign;
use vide_widgets::{DataColumn, TableColumn, TableSort, data_table, table, text};

fn strings(cells: &[&str]) -> Vec<Vec<String>> {
    cells.iter().map(|c| vec![(*c).to_owned()]).collect()
}

fn numbered(n: usize) -> Vec<Vec<String>> {
    (0..n).map(|i| vec![format!("Row {i}")]).collect()
}

/// Labels of the body cells from top to bottom. Headers start with `#`.
fn shown(ui: &mut TestUi) -> Vec<String> {
    let mut labels: Vec<_> = ui
        .all(Role::Label)
        .into_iter()
        .filter(|w| !w.accessibility.label.starts_with('#'))
        .collect();
    labels.sort_by(|a, b| a.bounds.y.total_cmp(&b.bounds.y));
    labels.into_iter().map(|w| w.accessibility.label).collect()
}

fn selected_y(ui: &mut TestUi) -> Option<f32> {
    ui.all(Role::TableRow)
        .into_iter()
        .find(|w| w.state.selected)
        .map(|w| w.bounds.y)
}

fn is_selected(ui: &mut TestUi, label: &str) -> bool {
    let y = ui.get(label).bounds.center().y;
    selected_y(ui).is_some_and(|top| y > top && y < top + 32.0)
}

type Fixture = (TestUi, Signal<Vec<Vec<String>>>, Signal<Option<usize>>);

fn string_table(data: Vec<Vec<String>>) -> Fixture {
    let out = Cell::new(None);
    let ui = TestUi::with_size(400.0, 400.0, |cx| {
        let rows = cx.signal(data);
        let selected = cx.signal(None);
        out.set(Some((rows, selected)));
        table(rows, vec![TableColumn::new("#Name")], selected)
    });
    let (rows, selected) = out.get().unwrap();
    (ui, rows, selected)
}

#[test]
fn header_click_reorders_rows() {
    let (mut ui, _, _) = string_table(strings(&["Grace", "ada", "Linus"]));
    ui.click("#Name");
    assert_eq!(shown(&mut ui), ["ada", "Grace", "Linus"]);
    ui.click("#Name ↑");
    assert_eq!(shown(&mut ui), ["Linus", "Grace", "ada"]);
}

#[test]
fn mixed_cells_sort_consistently() {
    let mut data: Vec<Vec<String>> = (0..200)
        .map(|i| match i % 4 {
            0 => vec![(i * 7 % 100).to_string()],
            1 => vec![format!("{}a", i % 10)],
            2 => vec!["NaN".into()],
            _ => vec!["-3".into()],
        })
        .collect();
    data.push(vec![]);
    let (mut ui, _, _) = string_table(data);
    ui.click("#Name");
    assert_eq!(shown(&mut ui)[0], "-3");
}

#[test]
fn changing_rows_updates_cells() {
    let (mut ui, rows, _) = string_table(strings(&["one", "two"]));
    rows.set(strings(&["three"]));
    assert_eq!(shown(&mut ui), ["three"]);
}

#[test]
fn selection_follows_the_row() {
    let (mut ui, _, selected) = string_table(strings(&["b", "c", "a"]));
    ui.click("b");
    assert_eq!(selected.get(), Some(0));
    ui.click("#Name");
    assert_eq!(selected.get(), Some(0));
    assert!(is_selected(&mut ui, "b"));
    ui.click("b");
    ui.key(Key::Down);
    assert_eq!(selected.get(), Some(1));
    ui.key(Key::Home);
    assert_eq!(selected.get(), Some(2));
    ui.key(Key::End);
    assert_eq!(selected.get(), Some(1));
    ui.key(Key::Up);
    assert_eq!(selected.get(), Some(0));
}

#[test]
fn large_tables_mount_only_visible_rows() {
    for n in [1_000, 10_000, 250_000] {
        let (mut ui, _, selected) = string_table(numbered(n));
        assert!(ui.all(Role::TableRow).len() < 40);
        assert!(ui.exists("Row 0"));

        ui.click("Row 1");
        ui.scroll((0.0, 320.0));
        let top = ui.all(Role::ScrollView)[0].bounds.y;
        let y = ui.get("Row 10").bounds.center().y;
        assert!((y - (top + 16.0)).abs() < 1.5, "{n}: row 10 at {y}");

        ui.key(Key::End);
        assert_eq!(selected.get(), Some(n - 1));
        let last = format!("Row {}", n - 1);
        assert!(is_selected(&mut ui, &last));
        let y = ui.get(&last).bounds.center().y;
        assert!((y - 384.0).abs() < 1.5, "{n}: last row at {y}");

        ui.key(Key::PageUp);
        let at = selected.get().unwrap();
        assert!(at < n - 5 && is_selected(&mut ui, &format!("Row {at}")));
        ui.key(Key::Home);
        assert!(is_selected(&mut ui, "Row 0"));
    }
}

#[test]
fn scrollbar_drags_and_shrinking_data_recovers() {
    let (mut ui, rows, selected) = string_table(numbered(10_000));
    let top = ui.all(Role::ScrollView)[0].bounds.y;
    ui.drag((396.0, top + 5.0), (396.0, 399.0));
    assert!(ui.exists("Row 9999"));
    assert_eq!(selected.get(), None);
    rows.set(numbered(3));
    assert_eq!(shown(&mut ui), ["Row 0", "Row 1", "Row 2"]);
    rows.set(Vec::new());
    assert!(shown(&mut ui).is_empty());
    ui.key(Key::Down);
}

#[test]
fn columns_line_up_across_rows() {
    let mut ui = TestUi::with_size(500.0, 300.0, |cx| {
        let rows = cx.signal(vec![
            vec!["a".into(), "x".into()],
            vec![
                "a much longer piece of text than fits here".into(),
                "y".into(),
            ],
        ]);
        let selected = cx.signal(None);
        table(
            rows,
            vec![TableColumn::new("A"), TableColumn::new("B")],
            selected,
        )
    });
    assert_eq!(ui.get("x").bounds.x, ui.get("y").bounds.x);
    assert_eq!(ui.get("B").bounds.x, ui.get("x").bounds.x);
}

#[derive(Clone, PartialEq)]
struct Entry {
    id: u32,
    name: &'static str,
    cents: i32,
    day: u32,
}

fn entries() -> Vec<Entry> {
    vec![
        Entry {
            id: 10,
            name: "Rent",
            cents: -120_000,
            day: 40,
        },
        Entry {
            id: 20,
            name: "Coffee",
            cents: -450,
            day: 5,
        },
        Entry {
            id: 30,
            name: "Salary",
            cents: 250_000,
            day: 12,
        },
    ]
}

fn money(cents: i32) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}${}", cents.abs() / 100)
}

fn name_column() -> DataColumn<Entry> {
    DataColumn::new("#Name", |e: &Entry| e.name)
}

fn order_after_sorting(column: DataColumn<Entry>) -> Vec<String> {
    let mut ui = TestUi::new(|cx| {
        let rows = cx.signal(entries());
        data_table(rows, vec![name_column(), column])
    });
    ui.click("#Key");
    shown(&mut ui)
        .into_iter()
        .filter(|s| ["Rent", "Coffee", "Salary"].contains(&s.as_str()))
        .collect()
}

#[test]
fn columns_sort_by_real_values() {
    let number = DataColumn::number("#Key", |e: &Entry| e.cents).format(|e| money(e.cents));
    assert_eq!(order_after_sorting(number), ["Rent", "Coffee", "Salary"]);
    let key = DataColumn::new("#Key", |e: &Entry| format!("day {}", e.day)).sort_by_key(|e| e.day);
    assert_eq!(order_after_sorting(key), ["Coffee", "Salary", "Rent"]);
    let by = DataColumn::new("#Key", |e: &Entry| e.id.to_string()).sort_by(|a, b| b.id.cmp(&a.id));
    assert_eq!(order_after_sorting(by), ["Salary", "Coffee", "Rent"]);
}

#[test]
fn unsortable_columns_ignore_clicks() {
    let column = DataColumn::new("#Key", |e: &Entry| e.id.to_string())
        .sort_by_key(|e| e.day)
        .sortable(false);
    assert_eq!(order_after_sorting(column), ["Rent", "Coffee", "Salary"]);
}

#[test]
fn numbers_align_right_with_equal_digits() {
    let mut ui = TestUi::with_size(400.0, 300.0, |cx| {
        let rows = cx.signal(vec![1111, 8888, 5]);
        data_table(
            rows,
            vec![
                DataColumn::new("#Mid", |n: &i32| format!("m{n}")).align(TextAlign::Center),
                DataColumn::number("#Num", |n: &i32| *n),
            ],
        )
    });
    let (a, b, c) = (
        ui.get("1111").bounds,
        ui.get("8888").bounds,
        ui.get("5").bounds,
    );
    assert!((a.width - b.width).abs() < 0.01, "{a:?} {b:?}");
    assert!((a.x + a.width - 390.0).abs() < 1.0);
    assert!((c.x + c.width - 390.0).abs() < 1.0);
    let header = ui.get("#Num").bounds;
    assert!((header.x + header.width - 390.0).abs() < 1.0);
    assert!((ui.get("m5").bounds.center().x - 100.0).abs() < 1.0);
}

#[test]
fn custom_cells_follow_their_rows() {
    let out = Cell::new(None);
    let mut ui = TestUi::new(|cx| {
        let rows = cx.signal(entries());
        let selected = cx.signal(None);
        out.set(Some((rows, selected)));
        data_table(
            rows,
            vec![name_column().cell(|e| {
                vide_core::row()
                    .child(text(format!("*{}", e.id)))
                    .child(text(e.name))
            })],
        )
        .selection(selected)
    });
    let (rows, selected) = out.get().unwrap();
    ui.click("#Name");
    assert!(ui.get("*20").bounds.y < ui.get("*10").bounds.y);
    ui.click("*20");
    assert_eq!(selected.get(), Some(1));
    rows.update(|r| r[1].name = "Tea");
    assert!(ui.exists("Tea") && !ui.exists("Coffee"));
}

#[test]
fn keyed_selection_survives_filtering() {
    let out = Cell::new(None);
    let mut ui = TestUi::new(|cx| {
        let hide = cx.signal(false);
        let rows = cx.memo(move || {
            let mut list = entries();
            if hide.get() {
                list.retain(|e| e.id != 10);
            }
            list
        });
        let selected = cx.signal(Some(30));
        let sort = cx.signal(Some(TableSort {
            column: 0,
            descending: true,
        }));
        out.set(Some((hide, selected, sort)));
        data_table(rows, vec![name_column()])
            .selection_by_key(|e| e.id, selected)
            .sort(sort)
    });
    let (hide, selected, sort) = out.get().unwrap();
    assert_eq!(shown(&mut ui), ["Salary", "Rent", "Coffee"]);
    assert!(is_selected(&mut ui, "Salary"));
    hide.set(true);
    assert!(is_selected(&mut ui, "Salary"));
    sort.set(None);
    assert_eq!(shown(&mut ui), ["Coffee", "Salary"]);
    ui.click("Coffee");
    assert_eq!(selected.get(), Some(20));
    selected.set(Some(10));
    assert_eq!(selected_y(&mut ui), None);
    hide.set(false);
    assert!(is_selected(&mut ui, "Rent"));
}
