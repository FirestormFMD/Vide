//! A dynamic list whose items keep their state as the list changes.
//!
//! Run with `cargo run --example task_list`.

use vide::prelude::*;

const IDEAS: [&str; 6] = [
    "Sketch the layout",
    "Pick an accent color",
    "Write the release notes",
    "Record a demo",
    "Review open issues",
    "Water the plants",
];

#[derive(Clone, PartialEq)]
struct Task {
    id: u32,
    title: &'static str,
    done: bool,
}

fn main() -> vide::Result<()> {
    App::new("Tasks").window(options(), tasks).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Tasks")
        .size(440, 480)
        .min_size(360, 300)
}

fn add(list: Signal<Vec<Task>>, next: Signal<u32>) {
    let id = next.get_untracked();
    next.set(id + 1);
    list.update(|l| {
        l.push(Task {
            id,
            title: IDEAS[id as usize % IDEAS.len()],
            done: false,
        });
    });
}

/// Builds the task list.
pub fn tasks(cx: Cx) -> impl IntoElement {
    let list = cx.signal(Vec::<Task>::new());
    let next = cx.signal(0);
    for _ in 0..3 {
        add(list, next);
    }
    list.update(|l| l[0].done = true);

    // ANCHOR: memo
    let remaining = cx.memo(move || list.with(|l| l.iter().filter(|t| !t.done).count()));
    // ANCHOR_END: memo

    column()
        .padding(24)
        .gap(16)
        // ANCHOR: shortcut
        .shortcut(Shortcut::primary('n'), move || add(list, next))
        // ANCHOR_END: shortcut
        .child(
            row()
                .align(Align::Center)
                .gap(8)
                .child(
                    column()
                        .child(text("Tasks").font_size(24).bold().role(Role::Heading))
                        .child(
                            text(move || format!("{} remaining", remaining.get()))
                                .color(move || Cx::current().theme().colors.muted),
                        ),
                )
                .child(spacer())
                .child(
                    button("Clear done")
                        .subtle()
                        .on_click(move |_| list.update(|l| l.retain(|t| !t.done))),
                )
                .child(
                    button("Add task")
                        .primary()
                        .on_click(move |_| add(list, next)),
                ),
        )
        .child(
            column()
                .gap(8)
                .grow(1)
                .clip()
                .role(Role::List)
                // ANCHOR: for_each
                .child(for_each(
                    list,
                    |task| task.id,
                    move |_, task| task_row(list, task),
                ))
                // ANCHOR_END: for_each
                // ANCHOR: show
                .child(show(
                    move || list.with(Vec::is_empty),
                    |_| {
                        column().padding(32).center().child(
                            text("All clear").color(move || Cx::current().theme().colors.muted),
                        )
                    },
                )),
            // ANCHOR_END: show
        )
}

fn task_row(list: Signal<Vec<Task>>, task: Signal<Task>) -> impl IntoElement {
    let id = task.with(|t| t.id);
    let done = move || task.with(|t| t.done);
    row()
        .role(Role::ListItem)
        .padding(Insets::xy(12.0, 8.0))
        .gap(8)
        .align(Align::Center)
        .background(|| Cx::current().theme().colors.surface)
        .border(1.0, || Cx::current().theme().colors.line)
        .radius(10)
        .child(column().size(10, 10).radius(5).background(move || {
            if done() {
                Cx::current().theme().colors.accent
            } else {
                Cx::current().theme().colors.raised
            }
        }))
        // ANCHOR: text
        .child(
            text(move || task.with(|t| t.title))
                .grow(1)
                .min_width(0)
                .truncate()
                .strikethrough(done)
                .color(move || {
                    if done() {
                        Cx::current().theme().colors.muted
                    } else {
                        Cx::current().theme().colors.text
                    }
                }),
        )
        // ANCHOR_END: text
        .child(
            button(move || if done() { "Undo" } else { "Done" })
                .id(format!("toggle-{id}"))
                .on_click(move |_| {
                    list.update(|l| {
                        if let Some(t) = l.iter_mut().find(|t| t.id == id) {
                            t.done = !t.done;
                        }
                    });
                }),
        )
        .child(
            button("Remove")
                .subtle()
                .id(format!("remove-{id}"))
                .on_click(move |_| list.update(|l| l.retain(|t| t.id != id))),
        )
}
