//! Tables, charts and a few of the newer controls.
//!
//! Run with `cargo run --example dashboard`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Dashboard")
        .window(WindowOptions::new("Dashboard").size(920, 640), dashboard)
        .run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Dashboard").size(920, 640)
}

/// Builds the dashboard. Vide calls this once.
pub fn dashboard(cx: Cx) -> impl IntoElement {
    // ANCHOR: table
    let rows = cx.signal(vec![
        vec!["Ada".into(), "36".into(), "London".into()],
        vec!["Grace".into(), "85".into(), "New York".into()],
        vec!["Alan".into(), "41".into(), "Wilmslow".into()],
    ]);
    let selected = cx.signal(None);
    // ANCHOR_END: table
    let day = cx.signal(Date::new(2027, 1, 1));
    let page = cx.signal(0usize);
    let tree_sel = cx.signal(None);
    let amount = cx.signal(4.0);
    let notice = cx.signal(Some("Dashboard ready".into()));

    column()
        .fill()
        .padding(20)
        .gap(12)
        .child(text("Dashboard").font_size(26))
        .child(toast(notice))
        .child(
            row()
                .gap(16)
                .grow(1)
                .child(column().gap(8).grow(1).child(text("People").bold()).child(
                    column().grow(1).child(table(
                        rows,
                        vec![
                            TableColumn::new("Name"),
                            TableColumn::new("Age").width(80.0),
                            TableColumn::new("City"),
                        ],
                        selected,
                    )),
                ))
                .child(
                    column()
                        .gap(8)
                        .width(320)
                        // ANCHOR: chart
                        .child(line_chart(vec![ChartSeries::new(
                            "Visits",
                            vec![3.0, 5.0, 4.0, 8.0, 6.0],
                        )]))
                        .child(bar_chart(vec![ChartSeries::new(
                            "Sales",
                            vec![2.0, 4.0, 3.0, 6.0],
                        )]))
                        // ANCHOR_END: chart
                        .child(date_picker(day))
                        .child(number_field(amount, 1.0))
                        .child(pagination(page, 3)),
                ),
        )
        .child(tree_view(
            vec![TreeNode::new("docs", "docs").children([
                TreeNode::new("book", "book"),
                TreeNode::new("arch", "architecture.md"),
            ])],
            tree_sel,
        ))
}
