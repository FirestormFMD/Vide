//! Try out light and dark color palettes on a mock finance home page.
//!
//! Run with `cargo run --example palette_tester`.

#[path = "palette_tester/model.rs"]
pub mod model;

use model::Token::{self, *};
use model::{Check, Choices, Palette, from_hsv, parse_hex, tightest, to_hex, to_hsv};
use vide::custom::{Accessibility, Event, EventCx, Invalidate, MeasureCx, PaintCx, Prop, Style};
use vide::custom::{Widget, WidgetState};
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Palette tester").window(options(), tester).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Palette tester").size(1280, 880)
}

// ---- state ----

#[derive(Clone, Copy)]
struct Editor {
    light: Signal<Choices>,
    dark: Signal<Choices>,
    scheme: Signal<ColorScheme>,
    token: Signal<Token>,
    hex: Signal<String>,
    hsv: Signal<[f32; 3]>,
    status: Signal<String>,
    palette: Memo<Palette>,
    checks: Memo<Vec<Check>>,
    page: Signal<usize>,
}

impl Editor {
    fn new(cx: &Cx) -> Self {
        let light = cx.signal(Choices::defaults(ColorScheme::Light));
        let dark = cx.signal(Choices::defaults(ColorScheme::Dark));
        let scheme = cx.signal(ColorScheme::Dark);
        let palette = cx.memo(move || match scheme.get() {
            ColorScheme::Light => light.get().resolve(),
            ColorScheme::Dark => dark.get().resolve(),
        });
        let editor = Self {
            light,
            dark,
            scheme,
            token: cx.signal(Accent),
            hex: cx.signal(String::new()),
            hsv: cx.signal([0.0; 3]),
            status: cx.signal(String::new()),
            palette,
            checks: cx.memo(move || palette.get().checks()),
            page: cx.signal(0),
        };
        editor.load();
        cx.effect(move || {
            let typed = editor.hex.get();
            vide::untracked(|| {
                let digits = typed.trim().trim_start_matches('#').len();
                if digits >= 6 {
                    editor.commit_hex(&typed);
                }
            });
        });
        editor
    }

    fn choices(self) -> Signal<Choices> {
        match self.scheme.get() {
            ColorScheme::Light => self.light,
            ColorScheme::Dark => self.dark,
        }
    }

    fn color(self, t: Token) -> Color {
        self.palette.with(|p| p[t])
    }

    fn current(self) -> Color {
        self.color(self.token.get())
    }

    /// Shows the selected color in the picker and the hex field.
    fn load(self) {
        vide::untracked(|| {
            let c = self.current();
            self.hex.set_if_changed(to_hex(c));
            self.sync_hsv(c);
        });
    }

    fn sync_hsv(self, c: Color) {
        let [h, s, v] = to_hsv(c);
        let old = self.hsv.get_untracked();
        // Gray and black have no hue of their own, so keep the last one.
        self.hsv.set(if v == 0.0 {
            [old[0], old[1], 0.0]
        } else if s == 0.0 {
            [old[0], 0.0, v]
        } else {
            [h, s, v]
        });
    }

    fn store(self, c: Color) {
        let t = self.token.get_untracked();
        vide::untracked(|| self.choices()).update(|ch| ch.set(t, c));
        self.status.set_if_changed(String::new());
    }

    fn commit_hex(self, typed: &str) {
        if let Some(c) = parse_hex(typed)
            && to_hex(c) != to_hex(self.current())
        {
            self.store(c);
            self.sync_hsv(c);
        }
    }

    fn pick(self, hsv: [f32; 3], alpha: f32) {
        vide::untracked(|| {
            self.hsv.set(hsv);
            let c = from_hsv(hsv, alpha);
            self.store(c);
            self.hex.set_if_changed(to_hex(c));
        });
    }

    fn select(self, t: Token) {
        self.token.set(t);
        self.load();
    }

    fn switch(self, scheme: ColorScheme) {
        self.scheme.set(scheme);
        self.status.set(String::new());
        self.load();
    }

    fn reset(self) {
        let scheme = self.scheme.get_untracked();
        vide::untracked(|| self.choices()).set(Choices::defaults(scheme));
        self.load();
        self.status
            .set(format!("{} palette reset.", scheme_name(scheme)));
    }

    fn clear(self) {
        let t = self.token.get_untracked();
        vide::untracked(|| self.choices()).update(|ch| ch.clear(t));
        self.load();
    }

    fn exported(self) -> String {
        model::export(&self.light.get(), &self.dark.get())
    }
}

fn scheme_name(s: ColorScheme) -> &'static str {
    match s {
        ColorScheme::Light => "Light",
        ColorScheme::Dark => "Dark",
    }
}

// ---- custom widgets ----

/// Gives its descendants their own theme, so the preview never affects the
/// settings panel.
struct Themed(Theme);

impl Widget for Themed {
    fn style(&self, _: WidgetState, style: &mut Style) {
        style.theme = self.0;
        style.background = self.0.colors.background.into();
        style.text_color = self.0.colors.text;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Field,
    Hue,
    Alpha,
}

/// One draggable part of the color picker.
struct Picker {
    editor: Editor,
    part: Part,
    dragging: bool,
}

impl Picker {
    fn apply(&self, x: f32, y: f32) {
        let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        let [h, s, v] = self.editor.hsv.get_untracked();
        let a = vide::untracked(|| self.editor.current()).to_f32()[3];
        match self.part {
            Part::Field => self.editor.pick([h, x, 1.0 - y], a),
            Part::Hue => self.editor.pick([x.min(0.999), s, v], a),
            Part::Alpha => self.editor.pick([h, s, v], x),
        }
    }

    fn follow(&self, cx: &EventCx, at: Point) {
        let b = cx.bounds();
        self.apply(at.x / b.width.max(1.0), at.y / b.height.max(1.0));
    }

    fn position(&self) -> (f32, f32) {
        let [h, s, v] = self.editor.hsv.get_untracked();
        match self.part {
            Part::Field => (s, 1.0 - v),
            Part::Hue => (h, 0.5),
            Part::Alpha => (vide::untracked(|| self.editor.current()).to_f32()[3], 0.5),
        }
    }
}

impl Widget for Picker {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> Size {
        Size::new(200.0, 14.0)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let b = cx.bounds();
        let [h, s, v] = self.editor.hsv.get_untracked();
        match self.part {
            Part::Field => {
                cx.fill_rect(b, from_hsv([h, 1.0, 1.0], 1.0));
                let clear = |c: Color| c.with_alpha(0.0);
                cx.fill_rect(b, Gradient::linear(90.0, Color::WHITE, clear(Color::WHITE)));
                cx.fill_rect(
                    b,
                    Gradient::linear(180.0, clear(Color::BLACK), Color::BLACK),
                );
            }
            Part::Hue => {
                let stops = (0..=6).map(|i| {
                    let t = i as f32 / 6.0;
                    (t, from_hsv([t, 1.0, 1.0], 1.0))
                });
                cx.fill_rect(b, Gradient::linear_stops(90.0, stops));
            }
            Part::Alpha => {
                let c = from_hsv([h, s, v], 1.0);
                cx.fill_rect(b, Color::hex(0x808080));
                cx.fill_rect(b, Gradient::linear(90.0, c.with_alpha(0.0), c));
            }
        }
        let (x, y) = self.position();
        let (mx, my) = (b.x + x * b.width, b.y + y * b.height);
        let knob = Rect::new(mx - 6.0, my - 6.0, 12.0, 12.0);
        cx.quad(
            Quad::new(knob, Color::TRANSPARENT)
                .radius(6.0)
                .border(3.0, Color::BLACK),
        );
        cx.quad(
            Quad::new(knob, Color::TRANSPARENT)
                .radius(6.0)
                .border(1.5, Color::WHITE),
        );
    }

    fn event(&mut self, cx: &mut EventCx, event: &Event) {
        match event {
            Event::PointerDown(e) => {
                self.dragging = true;
                cx.capture_pointer();
                self.follow(cx, e.position);
            }
            Event::PointerMove(e) if self.dragging => self.follow(cx, e.position),
            Event::PointerUp(_) => self.dragging = false,
            Event::KeyDown(k) => {
                let (dx, dy) = match k.key {
                    Key::Left => (-0.02, 0.0),
                    Key::Right => (0.02, 0.0),
                    Key::Up if self.part == Part::Field => (0.0, -0.02),
                    Key::Down if self.part == Part::Field => (0.0, 0.02),
                    Key::Up => (0.02, 0.0),
                    Key::Down => (-0.02, 0.0),
                    _ => return,
                };
                let (x, y) = self.position();
                self.apply(x + dx, y + dy);
                cx.prevent_default();
            }
            _ => {}
        }
    }

    fn accessibility(&self, info: &mut Accessibility) {
        info.role = Role::Slider;
        info.value = Some(to_hex(vide::untracked(|| self.editor.current())));
    }

    fn focusable(&self) -> bool {
        true
    }
}

fn picker(editor: Editor, part: Part, label: &str, height: f32) -> Element<Picker> {
    Element::new(Picker {
        editor,
        part,
        dragging: false,
    })
    .bind(
        Prop::bound(move || (editor.hsv.get(), editor.current())),
        Invalidate::Paint,
        |_, _| {},
    )
    .height(height)
    .label(label)
}

// ---- preview ----

fn fill(e: Editor, t: Token) -> impl Fn() -> Color + Copy {
    move || e.color(t)
}

fn card(e: Editor) -> Element {
    column()
        .padding(14)
        .gap(10)
        .radius(12)
        .background(fill(e, Surface))
        .border(1, fill(e, Line))
}

fn muted(e: Editor, s: &str) -> Element<vide::Text> {
    text(s).font_size(12).color(fill(e, Muted))
}

fn rule(e: Editor) -> Element {
    column().height(1).background(fill(e, Line))
}

fn change(cents: i32) -> (String, Token) {
    let (whole, part) = (cents.abs() / 100, cents.abs() % 100);
    let amount = if whole >= 1000 {
        format!("${},{:03}.{part:02}", whole / 1000, whole % 1000)
    } else {
        format!("${whole}.{part:02}")
    };
    match cents {
        1.. => (format!("▲ +{amount}"), Gain),
        0 => (format!("– {amount}"), Neutral),
        _ => (format!("▼ -{amount}"), Loss),
    }
}

fn pill(e: Editor, label: &str, t: Token) -> Element {
    row()
        .padding(Insets::xy(8.0, 2.0))
        .radius(10)
        .shrink(0)
        .background(move || e.palette.with(|p| p.tint(t)))
        .child(text(label).font_size(12).color(fill(e, t)))
}

fn notice(e: Editor, title: &str, body: &str, t: Token) -> Element {
    row()
        .grow(1)
        .min_width(0)
        .padding(Insets::xy(12.0, 8.0))
        .gap(8)
        .radius(8)
        .background(move || e.palette.with(|p| p.tint(t)))
        .border(1, fill(e, t))
        .child(text(title).bold().shrink(0).color(fill(e, t)))
        .child(text(body).truncate())
}

fn summary(e: Editor, label: &str, value: &str, cents: i32) -> Element {
    let (delta, t) = change(cents);
    card(e)
        .grow(1)
        .gap(2)
        .child(muted(e, label))
        .child(text(value).font_size(22).bold().tabular_numbers(true))
        .child(
            row()
                .gap(6)
                .align(Align::Center)
                .child(text(delta).color(fill(e, t)).tabular_numbers(true))
                .child(muted(e, "this month")),
        )
}

const SERIES: [(&str, [f32; 8]); 6] = [
    ("Total", [52.0, 55.0, 54.0, 60.0, 63.0, 62.0, 68.0, 72.0]),
    ("Stocks", [30.0, 33.0, 31.0, 36.0, 40.0, 38.0, 43.0, 46.0]),
    ("Bonds", [22.0, 23.0, 23.0, 24.0, 25.0, 25.0, 26.0, 27.0]),
    ("Property", [14.0, 15.0, 17.0, 16.0, 18.0, 20.0, 19.0, 21.0]),
    ("Cash", [10.0, 9.0, 11.0, 8.0, 9.0, 12.0, 10.0, 11.0]),
    ("Other", [4.0, 5.0, 4.0, 6.0, 5.0, 6.0, 7.0, 6.0]),
];

fn series(p: &Palette) -> Vec<ChartSeries> {
    let colors = std::iter::once(LineAccent).chain(Token::charts().iter().copied());
    SERIES
        .iter()
        .zip(colors)
        .map(|((name, values), t)| ChartSeries::new(*name, values.to_vec()).color(p[t]))
        .collect()
}

fn holding(
    e: Editor,
    mark: Option<&str>,
    name: &str,
    status: (&str, Token),
    value: &str,
    cents: i32,
) -> Element {
    let tile = row().size(26, 26).center().radius(6).shrink(0);
    let tile = match mark {
        Some(m) => tile
            .background(fill(e, ItemMark))
            .child(text(m).font_size(11).bold().color(fill(e, ItemMarkText))),
        None => tile
            .border(1.5, fill(e, UnknownItem))
            .child(text("?").bold().color(fill(e, UnknownItem))),
    };
    let (delta, t) = change(cents);
    row()
        .height(38)
        .padding(Insets::xy(10.0, 0.0))
        .gap(10)
        .align(Align::Center)
        .child(tile)
        .child(text(name).grow(1).truncate())
        .child(row().width(110).child(pill(e, status.0, status.1)))
        .child(
            text(value)
                .width(90)
                .text_align(TextAlign::End)
                .tabular_numbers(true),
        )
        .child(
            text(delta)
                .width(100)
                .text_align(TextAlign::End)
                .tabular_numbers(true)
                .color(fill(e, t)),
        )
}

fn holdings(e: Editor) -> Element {
    let head = |s: &str, w: f32| {
        let t = muted(e, s).width(w);
        if s == "Status" {
            t
        } else {
            t.text_align(TextAlign::End)
        }
    };
    column()
        .radius(8)
        .clip()
        .border(1, fill(e, Line))
        .child(
            row()
                .height(30)
                .padding(Insets::xy(10.0, 0.0))
                .gap(10)
                .align(Align::Center)
                .background(fill(e, Raised))
                .child(muted(e, "Holding").grow(1))
                .child(head("Status", 110.0))
                .child(head("Value", 90.0))
                .child(head("Change", 100.0)),
        )
        .child(
            holding(
                e,
                Some("NW"),
                "Northwind Index Fund",
                ("✓ Saved", Success),
                "$8,420",
                31250,
            )
            .background(fill(e, Selection)),
        )
        .child(rule(e))
        .child(holding(
            e,
            Some("CB"),
            "Cedar Bond Fund",
            ("! Overdue", Warning),
            "$3,150",
            -4820,
        ))
        .child(rule(e))
        .child(holding(
            e,
            Some("SV"),
            "Savings account",
            ("✓ Synced", Success),
            "$5,000",
            0,
        ))
        .child(rule(e))
        .child(holding(
            e,
            None,
            "Unknown holding",
            ("× Failed", Problem),
            "$240",
            -1205,
        ))
}

/// Samples of states that otherwise show only while interacting.
fn states(e: Editor) -> Element {
    let chip = |label: &str, bg: Token, fg: Token| {
        row()
            .padding(Insets::xy(8.0, 4.0))
            .radius(6)
            .background(fill(e, bg))
            .child(text(label).font_size(12).color(fill(e, fg)))
    };
    row()
        .gap(8)
        .wrap(true)
        .align(Align::Center)
        .child(muted(e, "States"))
        .child(chip("Hover", RaisedHover, Text))
        .child(chip("Pressed", RaisedPress, Text))
        .child(chip("Hover", AccentHover, OnAccent))
        .child(chip("Pressed", AccentPress, OnAccent))
        .child(chip("Focus", Raised, Text).border(2, fill(e, Focus)))
        .child(
            row()
                .align(Align::Center)
                .child(
                    row()
                        .background(fill(e, Selection))
                        .child(text("Selected").font_size(12)),
                )
                .child(column().size(2, 16).background(fill(e, Caret))),
        )
        .child(
            row()
                .padding(5)
                .radius(6)
                .background(fill(e, Accent))
                .child(
                    row()
                        .padding(Insets::xy(8.0, 2.0))
                        .radius(4)
                        .background(fill(e, Scrim))
                        .child(chip("Scrim", Surface, Text)),
                ),
        )
}

fn preview(cx: &Cx, e: Editor) -> Element<Themed> {
    let search = cx.signal(String::new());
    let auto = cx.signal(true);
    let data = cx.signal(series(&e.palette.get_untracked()));
    cx.effect(move || data.set_if_changed(series(&e.palette.get())));
    let months = ["May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].map(String::from);

    let overview = column()
        .gap(14)
        .child(
            row()
                .gap(12)
                .child(summary(e, "Net worth", "$72,480", 124050))
                .child(summary(e, "Investments", "$46,210", -38215))
                .child(summary(e, "Cash", "$11,000", 0)),
        )
        .child(
            row()
                .gap(12)
                .child(notice(e, "⚠ Warning", "Budget is 90% used.", Warning))
                .child(notice(e, "× Error", "Sign-in failed.", Problem)),
        )
        .child(
            card(e)
                .child(
                    row()
                        .align(Align::Center)
                        .child(text("Portfolio").font_size(16).bold())
                        .child(spacer())
                        .child(muted(e, "Last 8 months, in thousands")),
                )
                .child(
                    line_chart(Vec::new())
                        .series(data)
                        .labels(months.to_vec())
                        .format_tick(|v| format!("${v}k"))
                        .format_value(|v| format!("${v}k"))
                        .label("Portfolio chart")
                        .size(Length::Fill, 190),
                ),
        )
        .child(
            row()
                .gap(12)
                .child(
                    column()
                        .grow(2.4)
                        .min_width(0)
                        .child(card(e).child(holdings(e))),
                )
                .child(
                    card(e)
                        .grow(1.0)
                        .min_width(0)
                        .child(
                            row()
                                .align(Align::Center)
                                .child(text("Savings goal").font_size(16).bold().grow(1).truncate())
                                .child(switch("Auto", auto).label("Automatic deposits")),
                        )
                        .child(progress(0.64).label("Savings goal progress"))
                        .child(muted(e, "64% of $20,000"))
                        .child(
                            text_field(search)
                                .placeholder("Add amount")
                                .label("Add amount"),
                        )
                        .child(button("Deposit").primary().align_self(Align::Stretch))
                        .child(
                            row()
                                .padding(Insets::xy(14.0, 8.0))
                                .justify(Justify::Center)
                                .radius(8)
                                .role(Role::Button)
                                .border(1, fill(e, Danger))
                                .hover_background(move || e.palette.with(|p| p.tint(Danger)))
                                .on_click(|_| {})
                                .child(text("× Wipe savings data").color(fill(e, Danger))),
                        ),
                ),
        )
        .child(states(e));

    let page = column()
        .padding(20)
        .gap(14)
        .child(
            row()
                .gap(8)
                .align(Align::Center)
                .child(
                    column()
                        .child(text("Good morning").font_size(24).bold())
                        .child(muted(e, "Here is how your money is doing.")),
                )
                .child(spacer())
                .child(button("Export").subtle())
                .child(button("Transfer"))
                .child(button("+ New account").primary()),
        )
        .child(
            row().gap(4).role(Role::TabList).children(
                ["Overview", "Accounts", "Budgets"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, name)| {
                        button(name)
                            .subtle()
                            .role(Role::Tab)
                            .selected(move || e.page.get() == i)
                            .on_click(move |_| e.page.set(i))
                    }),
            ),
        )
        .child(overview);

    Element::new(Themed(Theme::dark()))
        .bind(
            Prop::bound(move || e.palette.get().theme()),
            Invalidate::Style,
            |w, t| w.0 = t,
        )
        .grow(1)
        .min_width(0)
        .scroll(true)
        .id("preview")
        .child(page)
}

// ---- settings ----

/// What a color is for, shown in the editor.
fn purpose(t: Token) -> &'static str {
    match t {
        LineAccent => "Sliders, switches, progress and chart lines. From accent.",
        Warning => "Needs attention, such as something overdue.",
        Problem => "Errors, such as a failed sign-in. From loss.",
        Danger => "Irreversible actions, such as wiping data. From loss.",
        Success => "Finished actions. From gain.",
        ItemMark => "Item tile. From accent.",
        ItemMarkText => "Text on an item tile. From on-accent.",
        UnknownItem => "Unknown items. From muted.",
        _ => "",
    }
}

const PANEL: Theme = Theme::dark();
const PASS: Color = Color::hex(0x5FD39A);
const FAIL: Color = Color::hex(0xFF8A80);

fn hint(s: impl Into<String>) -> Element<vide::Text> {
    text(s.into()).font_size(12).color(PANEL.colors.muted)
}

fn verdict(c: &Check) -> String {
    let mark = if c.passes() { "✓" } else { "× Fail" };
    format!("{mark} {}", c.ratio_text())
}

fn verdict_color(c: Option<&Check>) -> Color {
    match c {
        Some(c) if c.passes() => PASS,
        Some(_) => FAIL,
        None => PANEL.colors.muted,
    }
}

fn swatch(e: Editor, t: Token) -> Element {
    column()
        .size(20, 20)
        .radius(5)
        .background(fill(e, t))
        .border(1, Color::rgba(255, 255, 255, 70))
}

fn token_row(e: Editor, t: Token) -> Element {
    let check = move || e.checks.with(|c| tightest(c, t));
    row()
        .height(30)
        .shrink(0)
        .padding(Insets::xy(8.0, 0.0))
        .gap(10)
        .align(Align::Center)
        .radius(6)
        .role(Role::Button)
        .id(format!("token-{}", t.name()))
        .selected(move || e.token.get() == t)
        .background(move || {
            if e.token.get() == t {
                PANEL.colors.selection
            } else {
                Color::TRANSPARENT
            }
        })
        .hover_background(PANEL.colors.raised_hover)
        .on_click(move |_| e.select(t))
        .child(swatch(e, t))
        .child(text(t.name()).grow(1).truncate())
        .child(
            text(move || {
                if t.optional() && e.choices().get().get(t).is_none() {
                    "auto".to_owned()
                } else {
                    to_hex(e.color(t))
                }
            })
            .font_size(12)
            .color(PANEL.colors.muted)
            .tabular_numbers(true),
        )
        .child(
            text(move || check().map_or("–".into(), |c| verdict(&c)))
                .width(92)
                .font_size(12)
                .text_align(TextAlign::End)
                .tabular_numbers(true)
                .color(move || verdict_color(check().as_ref())),
        )
}

fn token_list(e: Editor, tokens: &[Token]) -> Element {
    column().children(tokens.iter().map(|&t| token_row(e, t)))
}

fn check_list(e: Editor) -> Element {
    let count = e.checks.get_untracked().len();
    let sorted = move || {
        let mut list = e.checks.get();
        list.sort_by_key(Check::passes);
        list
    };
    column().children((0..count).map(move |i| {
        let at = move || sorted().swap_remove(i);
        row()
            .padding(Insets::xy(8.0, 4.0))
            .gap(8)
            .align(Align::Center)
            .radius(6)
            .role(Role::Button)
            .hover_background(PANEL.colors.raised_hover)
            .on_click(move |_| e.select(at().fg))
            .child(
                row()
                    .size(28, 24)
                    .center()
                    .radius(4)
                    .background(move || at().ground)
                    .child(
                        text("Aa")
                            .font_size(12)
                            .bold()
                            .color(move || e.color(at().fg)),
                    ),
            )
            .child(
                column()
                    .grow(1)
                    .min_width(0)
                    .child(
                        text(move || format!("{} on {}", at().fg.name(), at().on))
                            .font_size(13)
                            .truncate(),
                    )
                    .child(hint_live(move || {
                        let c = at();
                        let kind = if c.min > 4.0 { "Text" } else { "Graphic" };
                        format!("{kind}, needs {}:1", c.min)
                    })),
            )
            .child(
                text(move || verdict(&at()))
                    .font_size(12)
                    .tabular_numbers(true)
                    .color(move || verdict_color(Some(&at()))),
            )
    }))
}

fn hint_live(f: impl Fn() -> String + 'static) -> Element<vide::Text> {
    text(f).font_size(12).color(PANEL.colors.muted)
}

fn inspector(e: Editor) -> Element {
    let check = move || e.checks.with(|c| tightest(c, e.token.get()));
    let overridden = move || {
        let t = e.token.get();
        t.optional() && e.choices().get().get(t).is_some()
    };
    column()
        .gap(8)
        .padding(12)
        .radius(10)
        .shrink(0)
        .background(PANEL.colors.background)
        .border(1, PANEL.colors.line)
        .child(
            row()
                .height(30)
                .gap(8)
                .align(Align::Center)
                .child(text(move || e.token.get().name()).bold().grow(1))
                .child(
                    button("Use auto")
                        .padding(Insets::xy(10.0, 4.0))
                        .hidden(move || !overridden())
                        .on_click(move |_| e.clear()),
                )
                .child(
                    text_field(e.hex)
                        .label("Hex color")
                        .width(120)
                        .height(30)
                        .padding(Insets::xy(8.0, 5.0))
                        .on_focus(move |focused| {
                            if !focused {
                                e.commit_hex(&e.hex.get_untracked());
                                e.load();
                            }
                        }),
                ),
        )
        .child(
            text("× Enter a hex color such as #1F5FBF or #1F5FBF80.")
                .font_size(12)
                .color(FAIL)
                .hidden(move || e.hex.with(|h| parse_hex(h).is_some())),
        )
        .child(
            hint_live(move || purpose(e.token.get()).to_owned())
                .hidden(move || purpose(e.token.get()).is_empty()),
        )
        .child(picker(e, Part::Field, "Saturation and brightness", 110.0))
        .child(picker(e, Part::Hue, "Hue", 14.0))
        .child(
            row()
                .gap(8)
                .align(Align::Center)
                .child(hint("Opacity"))
                .child(picker(e, Part::Alpha, "Opacity", 14.0).grow(1)),
        )
        .child(
            hint_live(move || match check() {
                Some(c) => format!(
                    "{} · {} on {} (needs {}:1)",
                    verdict(&c),
                    c.fg.name(),
                    c.on,
                    c.min
                ),
                None => "No contrast requirement for this color.".into(),
            })
            .color(move || verdict_color(check().as_ref())),
        )
}

fn settings(cx: &Cx, e: Editor) -> Element {
    let section = cx.signal(0usize);
    let failures = move || e.checks.with(|c| c.iter().filter(|c| !c.passes()).count());
    let mode = |s: ColorScheme| {
        button(scheme_name(s))
            .grow(1)
            .selected(move || e.scheme.get() == s)
            .on_click(move |_| e.switch(s))
    };
    let tab = |i: usize, name: &'static str| {
        button(name)
            .subtle()
            .role(Role::Tab)
            .padding(Insets::xy(10.0, 5.0))
            .selected(move || section.get() == i)
            .on_click(move |_| section.set(i))
    };
    let pane = move |i: usize, body: Element| {
        scroll_view(body.padding(Insets::new(0.0, 10.0, 8.0, 0.0)))
            .hidden(move || section.get() != i)
    };
    let exported = cx.signal(String::new());
    cx.effect(move || exported.set_if_changed(e.exported()));
    let clip = cx.clone();

    column()
        .width(400)
        .padding(16)
        .gap(10)
        .background(PANEL.colors.surface)
        .child(text("Palette").font_size(20).bold())
        .child(
            row()
                .gap(8)
                .child(mode(ColorScheme::Light))
                .child(mode(ColorScheme::Dark)),
        )
        .child(
            row()
                .gap(8)
                .child(
                    button(move || format!("Reset {}", scheme_name(e.scheme.get()).to_lowercase()))
                        .grow(1)
                        .on_click(move |_| e.reset()),
                )
                .child(button("Copy JSON").primary().grow(1).on_click(move |_| {
                    clip.set_clipboard_text(&e.exported());
                    e.status.set("✓ Copied both palettes as JSON.".into());
                })),
        )
        .child(
            text(move || e.status.get())
                .font_size(12)
                .color(PASS)
                .hidden(move || e.status.with(String::is_empty)),
        )
        .child(
            text(move || match failures() {
                0 => "✓ All contrast checks pass".to_owned(),
                1 => "× 1 contrast check fails".to_owned(),
                n => format!("× {n} contrast checks fail"),
            })
            .bold()
            .color(move || if failures() == 0 { PASS } else { FAIL }),
        )
        .child(inspector(e))
        .child(
            row()
                .gap(4)
                .role(Role::TabList)
                .child(tab(0, "Main"))
                .child(tab(1, "Derived"))
                .child(tab(2, "Contrast"))
                .child(tab(3, "JSON")),
        )
        .child(pane(
            0,
            column()
                .gap(8)
                .child(token_list(e, Token::main()))
                .child(hint("Optional accent for lines and indicators."))
                .child(token_list(e, &[LineAccent]))
                .child(hint(
                    "Optional chart colors. The first series uses line-accent.",
                ))
                .child(token_list(e, Token::charts())),
        ))
        .child(pane(
            1,
            column()
                .gap(8)
                .child(hint(
                    "Computed from the main colors. Edit one to override it.",
                ))
                .child(token_list(e, Token::derived())),
        ))
        .child(pane(2, check_list(e)))
        .child(pane(
            3,
            column()
                .gap(8)
                .child(hint("Both palettes. Edits here are not applied."))
                .child(
                    text_area(exported)
                        .label("Palette JSON")
                        .font_family(FontFamily::Monospace)
                        .font_size(12)
                        .height(320),
                ),
        ))
}

/// Builds the palette tester. Vide calls this once.
pub fn tester(cx: Cx) -> impl IntoElement {
    // The window keeps a fixed theme; only the preview follows the palette.
    cx.set_theme(PANEL);
    let e = Editor::new(&cx);
    row()
        .fill()
        .background(PANEL.colors.background)
        .child(preview(&cx, e))
        .child(settings(&cx, e))
}
