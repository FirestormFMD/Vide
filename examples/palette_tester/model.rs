//! Palette tokens, derived colors, contrast checks and export.

use vide::prelude::*;

macro_rules! tokens {
    ($($t:ident = $name:literal,)*) => {
        /// One named color of a palette.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Token { $(#[doc = concat!("The `", $name, "` color.")] $t,)* }

        impl Token {
            /// Every token, main colors first.
            pub const ALL: &[Token] = &[$(Token::$t,)*];

            /// The name shown and exported.
            pub fn name(self) -> &'static str {
                match self { $(Token::$t => $name,)* }
            }
        }
    };
}

tokens! {
    Background = "background",
    Surface = "surface",
    Raised = "raised",
    Text = "text",
    Accent = "accent",
    Gain = "gain",
    Loss = "loss",
    Warning = "warning",
    Chart2 = "chart-2",
    Chart3 = "chart-3",
    Chart4 = "chart-4",
    Chart5 = "chart-5",
    Chart6 = "chart-6",
    Muted = "muted",
    Line = "line",
    RaisedHover = "raised-hover",
    RaisedPress = "raised-press",
    AccentHover = "accent-hover",
    AccentPress = "accent-press",
    OnAccent = "on-accent",
    Focus = "focus",
    Selection = "selection",
    Caret = "caret",
    Track = "track",
    Scrim = "scrim",
    Neutral = "neutral",
    Problem = "problem",
    Danger = "danger",
    Success = "success",
    ItemMark = "item-mark",
    ItemMarkText = "item-mark-text",
    UnknownItem = "unknown-item",
}

use Token::*;

const COUNT: usize = Token::ALL.len();
/// Number of required main colors.
pub const MAIN: usize = 8;
/// Number of main and chart colors.
pub const CHART_END: usize = 13;

impl Token {
    /// The main colors every palette sets.
    pub fn main() -> &'static [Token] {
        &Self::ALL[..MAIN]
    }
    /// The optional chart colors.
    pub fn charts() -> &'static [Token] {
        &Self::ALL[MAIN..CHART_END]
    }
    /// The colors computed from the main ones.
    pub fn derived() -> &'static [Token] {
        &Self::ALL[CHART_END..]
    }
    /// Whether the color may be left to be computed.
    pub fn optional(self) -> bool {
        self as usize >= MAIN
    }
}

/// Rounds to 8 bits per channel, so what is shown matches what is exported.
pub fn snap(c: Color) -> Color {
    let [r, g, b, a] = c.to_rgba8();
    Color::rgba(r, g, b, a)
}

/// Writes `#RRGGBB`, or `#RRGGBBAA` when translucent.
pub fn to_hex(c: Color) -> String {
    let [r, g, b, a] = c.to_rgba8();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// Reads `RGB`, `RRGGBB` or `RRGGBBAA` with an optional `#`.
pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    if !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        3 => {
            let d = |shift: u32| ((v >> shift) & 0xF) as u8 * 17;
            Some(Color::rgb(d(8), d(4), d(0)))
        }
        6 => Some(Color::hex(v)),
        8 => {
            let [r, g, b, a] = v.to_be_bytes();
            Some(Color::rgba(r, g, b, a))
        }
        _ => None,
    }
}

/// Paints `top` over an opaque `bottom`.
pub fn over(top: Color, bottom: Color) -> Color {
    let [r, g, b, a] = top.to_f32();
    let [r2, g2, b2, _] = bottom.to_f32();
    let mix = |x: f32, y: f32| x * a + y * (1.0 - a);
    Color::from_f32(mix(r, r2), mix(g, g2), mix(b, b2), 1.0)
}

fn luminance(c: Color) -> f32 {
    let [r, g, b, _] = c.to_f32().map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG contrast ratio of `fg` painted over `bg`.
pub fn contrast(fg: Color, bg: Color) -> f32 {
    let (a, b) = (luminance(over(fg, bg)), luminance(bg));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn worst(fg: Color, bgs: &[Color]) -> f32 {
    bgs.iter()
        .map(|&b| contrast(fg, b))
        .fold(f32::MAX, f32::min)
}

fn extreme(bgs: &[Color]) -> Color {
    if worst(Color::WHITE, bgs) >= worst(Color::BLACK, bgs) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

/// Moves `c` toward black or white until it reaches `target` on every background.
fn ensure(c: Color, bgs: &[Color], target: f32) -> Color {
    let end = extreme(bgs);
    (0..=40)
        .map(|i| snap(c.mix_oklab(end, i as f32 / 40.0)))
        .find(|&x| worst(x, bgs) >= target)
        .unwrap_or(end)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    snap(a.mix_oklab(b, t))
}

fn alpha(c: Color, a: f32) -> Color {
    snap(c.with_alpha(a))
}

/// Opacity of the tint behind warning, error and status messages.
pub const TINT: f32 = 0.12;

/// What the user chose for one scheme. `None` means computed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choices {
    /// Light or dark.
    pub scheme: ColorScheme,
    set: [Option<Color>; COUNT],
}

impl Choices {
    /// The starting palette for a scheme.
    pub fn defaults(scheme: ColorScheme) -> Self {
        let main = match scheme {
            ColorScheme::Dark => [
                0x11161C, 0x1A2129, 0x26303B, 0xE6ECF2, 0x6AA8FF, 0x4CC38A, 0xF47C7C, 0xE8B04B,
            ],
            ColorScheme::Light => [
                0xF2F4F7, 0xFFFFFF, 0xE6EAF0, 0x18212B, 0x1F5FBF, 0x17703F, 0xB3261E, 0x8A5300,
            ],
        };
        let mut set = [None; COUNT];
        for (slot, hex) in set.iter_mut().zip(main) {
            *slot = Some(Color::hex(hex));
        }
        Self { scheme, set }
    }

    /// The chosen color, if any.
    pub fn get(&self, t: Token) -> Option<Color> {
        self.set[t as usize]
    }

    /// Chooses a color.
    pub fn set(&mut self, t: Token, c: Color) {
        self.set[t as usize] = Some(snap(c));
    }

    /// Returns an optional color to its computed value.
    pub fn clear(&mut self, t: Token) {
        if t.optional() {
            self.set[t as usize] = None;
        }
    }

    /// Computes every color.
    pub fn resolve(&self) -> Palette {
        let dark = self.scheme == ColorScheme::Dark;
        let mut p = Palette {
            scheme: self.scheme,
            colors: [Color::BLACK; COUNT],
        };
        let mut put = |t: Token, auto: &dyn Fn(&Palette) -> Color| {
            p.colors[t as usize] = self.get(t).unwrap_or_else(|| auto(&p));
        };
        for &t in Token::main() {
            put(t, &|_| Color::BLACK);
        }

        let base: [u32; 7] = if dark {
            [
                0xF0B429, 0x6EA0FF, 0xF0716B, 0xB18CF0, 0x5CC98A, 0xF08CC8, 0x3CCFC4,
            ]
        } else {
            [
                0xB86E00, 0x2F6BD8, 0xC93A35, 0x7B4FC4, 0x23854B, 0xC23C8E, 0x0B8A82,
            ]
        };
        let [_, a0, b0, _] = self.get(Accent).unwrap_or(Color::BLACK).to_oklab();
        let (mut far, near): (Vec<Color>, Vec<Color>) =
            base.into_iter().map(Color::hex).partition(|c| {
                let [_, a, b, _] = c.to_oklab();
                (a - a0).hypot(b - b0) > 0.07
            });
        far.extend(near);
        for (&t, &c) in Token::charts().iter().zip(&far) {
            put(t, &|p| ensure(c, &[p.ground(Surface)], 3.1));
        }

        let grounds = |p: &Palette| [p.ground(Background), p.ground(Surface), p.ground(Raised)];
        let pages = |p: &Palette| [p.ground(Background), p.ground(Surface)];
        let tinted = |p: &Palette, c: Color| {
            let s = p.ground(Surface);
            let first = ensure(c, &pages(p), 4.6);
            ensure(first, &[s, over(first.with_alpha(TINT), s)], 4.6)
        };

        put(Muted, &|p| {
            ensure(mix(p[Text], p[Surface], 0.4), &grounds(p), 4.6)
        });
        put(Line, &|p| alpha(p[Text], 0.14));
        put(RaisedHover, &|p| mix(p[Raised], p[Text], 0.08));
        put(RaisedPress, &|p| mix(p[Raised], p[Text], 0.16));
        put(OnAccent, &|p| {
            let soft = mix(extreme(&[p.ground(Accent)]), p[Accent], 0.12);
            ensure(soft, &[p.ground(Accent)], 4.6)
        });
        // Shift away from the label color so the label stays readable.
        let away = |p: &Palette| {
            if luminance(p[OnAccent]) > luminance(p[Accent]) {
                Color::BLACK
            } else {
                Color::WHITE
            }
        };
        put(AccentHover, &|p| mix(p[Accent], away(p), 0.12));
        put(AccentPress, &|p| mix(p[Accent], away(p), 0.24));
        put(Focus, &|p| ensure(p[Accent], &pages(p), 3.1));
        put(Selection, &|p| alpha(p[Accent], 0.25));
        put(Caret, &|p| p[Text]);
        put(Track, &|p| mix(p[Surface], p[Text], 0.15));
        put(Scrim, &|p| {
            if dark {
                Color::rgba(0, 0, 0, 140)
            } else {
                alpha(mix(p[Text], Color::BLACK, 0.3), 0.45)
            }
        });
        put(Neutral, &|p| ensure(p[Muted], &grounds(p), 4.6));
        put(Problem, &|p| tinted(p, mix(p[Warning], p[Loss], 0.5)));
        put(Danger, &|p| tinted(p, p[Loss]));
        put(Success, &|p| tinted(p, p[Gain]));
        put(ItemMark, &|p| mix(p[Surface], p[Accent], 0.25));
        put(ItemMarkText, &|p| {
            ensure(p[Accent], &[p.ground(ItemMark)], 4.6)
        });
        put(UnknownItem, &|p| {
            ensure(mix(p[Muted], p[Warning], 0.3), &pages(p), 4.6)
        });
        p
    }
}

/// A full set of colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Light or dark.
    pub scheme: ColorScheme,
    colors: [Color; COUNT],
}

impl std::ops::Index<Token> for Palette {
    type Output = Color;
    fn index(&self, t: Token) -> &Color {
        &self.colors[t as usize]
    }
}

/// One contrast requirement.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// The color in front.
    pub fg: Token,
    /// The color behind.
    pub bg: Token,
    /// What is behind, in words.
    pub on: String,
    /// The opaque color behind.
    pub ground: Color,
    /// Measured ratio.
    pub ratio: f32,
    /// Required ratio.
    pub min: f32,
}

impl Check {
    /// Whether the requirement is met.
    pub fn passes(&self) -> bool {
        self.ratio >= self.min
    }

    /// The ratio rounded down, so a failure never reads as the limit.
    pub fn ratio_text(&self) -> String {
        format!("{:.2}:1", (self.ratio * 100.0).floor() / 100.0)
    }
}

impl Palette {
    /// A color as it appears over the page.
    pub fn ground(&self, t: Token) -> Color {
        let base = if self.scheme == ColorScheme::Dark {
            Color::BLACK
        } else {
            Color::WHITE
        };
        let page = over(self[Background], base);
        match t {
            Background => page,
            Surface => over(self[Surface], page),
            _ => over(self[t], over(self[Surface], page)),
        }
    }

    /// The tint behind a message in color `t`.
    pub fn tint(&self, t: Token) -> Color {
        self[t].with_alpha(TINT * self[t].to_f32()[3])
    }

    /// The Vide theme for built-in controls.
    pub fn theme(&self) -> Theme {
        let mut theme = match self.scheme {
            ColorScheme::Dark => Theme::dark(),
            ColorScheme::Light => Theme::light(),
        };
        let c = &mut theme.colors;
        c.background = self[Background];
        c.surface = self[Surface];
        c.raised = self[Raised];
        c.raised_hover = self[RaisedHover];
        c.raised_press = self[RaisedPress];
        c.line = self[Line];
        c.text = self[Text];
        c.muted = self[Muted];
        c.accent = self[Accent];
        c.accent_hover = self[AccentHover];
        c.accent_press = self[AccentPress];
        c.on_accent = self[OnAccent];
        c.focus = self[Focus];
        c.scrim = self[Scrim];
        c.selection = self[Selection];
        c.caret = self[Caret];
        c.track = self[Track];
        theme
    }

    /// Every contrast requirement of the preview.
    pub fn checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let mut add = |fg: Token, bg: Token, on: String, ground: Color, min: f32| {
            out.push(Check {
                fg,
                bg,
                on,
                ground,
                ratio: contrast(self[fg], ground),
                min,
            });
        };
        let text = [
            (Text, Background),
            (Text, Surface),
            (Text, Raised),
            (Text, RaisedHover),
            (Text, RaisedPress),
            (Text, Selection),
            (Muted, Background),
            (Muted, Surface),
            (Muted, Raised),
            (OnAccent, Accent),
            (OnAccent, AccentHover),
            (OnAccent, AccentPress),
            (Gain, Surface),
            (Loss, Surface),
            (Neutral, Surface),
            (ItemMarkText, ItemMark),
            (UnknownItem, Surface),
        ];
        for (fg, bg) in text {
            add(fg, bg, bg.name().into(), self.ground(bg), 4.5);
        }
        for fg in [Warning, Problem, Danger, Success] {
            let ground = over(self.tint(fg), self.ground(Surface));
            add(fg, Surface, "its tint on surface".into(), ground, 4.5);
        }
        let marks = [
            (Focus, Background),
            (Focus, Surface),
            (Caret, Surface),
            (Accent, Surface),
            (Accent, Track),
        ];
        for (fg, bg) in marks {
            add(fg, bg, bg.name().into(), self.ground(bg), 3.0);
        }
        for &fg in Token::charts() {
            add(fg, Surface, "surface".into(), self.ground(Surface), 3.0);
        }
        out
    }
}

/// The check closest to failing that involves `t`.
pub fn tightest(checks: &[Check], t: Token) -> Option<Check> {
    let pick = |front: bool| {
        checks
            .iter()
            .filter(|c| if front { c.fg == t } else { c.bg == t })
            .min_by(|a, b| (a.ratio / a.min).total_cmp(&(b.ratio / b.min)))
            .cloned()
    };
    pick(true).or_else(|| pick(false))
}

/// Both palettes as JSON.
pub fn export(light: &Choices, dark: &Choices) -> String {
    let section = |name: &str, choices: &Choices| {
        let p = choices.resolve();
        let lines: Vec<String> = Token::ALL
            .iter()
            .map(|&t| format!("    \"{}\": \"{}\"", t.name(), to_hex(p[t])))
            .collect();
        format!("  \"{name}\": {{\n{}\n  }}", lines.join(",\n"))
    };
    format!(
        "{{\n{},\n{}\n}}\n",
        section("light", light),
        section("dark", dark)
    )
}

/// Hue in 0..1, saturation and value.
pub fn to_hsv(c: Color) -> [f32; 3] {
    let [r, g, b, _] = c.to_f32();
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max]
}

/// Converts hue, saturation and value back to a color.
pub fn from_hsv([h, s, v]: [f32; 3], a: f32) -> Color {
    let f = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    snap(Color::from_f32(f(5.0), f(3.0), f(1.0), a))
}
