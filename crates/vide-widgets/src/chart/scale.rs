//! Value axes and number formatting.

/// A value axis with evenly spaced, round tick values.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub ticks: Vec<f64>,
}

impl Scale {
    /// Covers `min..=max` with about `target` intervals.
    pub fn new(min: f64, max: f64, target: usize) -> Self {
        let (mut min, mut max) = (min, max);
        if !min.is_finite() || !max.is_finite() || max < min {
            (min, max) = (0.0, 1.0);
        }
        if max - min <= min.abs().max(max.abs()) * 1e-9 {
            let pad = if min == 0.0 {
                1.0
            } else {
                (min.abs() * 0.1).max(1.0)
            };
            min -= pad;
            max += pad;
        }
        let raw = (max - min) / target.max(1) as f64;
        let magnitude = 10f64.powf(raw.log10().floor());
        let fraction = raw / magnitude;
        let nice = if fraction < 1.5 {
            1.0
        } else if fraction < 3.0 {
            2.0
        } else if fraction < 7.0 {
            5.0
        } else {
            10.0
        };
        let step = nice * magnitude;
        let first = (min / step + 1e-9).floor();
        let last = (max / step - 1e-9).ceil().max(first + 1.0);
        let count = (last - first) as usize;
        let ticks: Vec<f64> = (0..=count)
            .map(|i| {
                let v = (first + i as f64) * step;
                if v == 0.0 { 0.0 } else { v }
            })
            .collect();
        Self {
            min: ticks[0],
            max: ticks[count],
            step,
            ticks,
        }
    }

    /// Position of `value` from 0 at the bottom to 1 at the top.
    pub fn fraction(&self, value: f64) -> f32 {
        ((value - self.min) / (self.max - self.min)) as f32
    }

    pub fn has_zero(&self) -> bool {
        self.min <= 0.0 && self.max >= 0.0
    }

    /// Default text for a tick on this axis.
    pub fn tick_text(&self, value: f64) -> String {
        let largest = self.min.abs().max(self.max.abs());
        let (divisor, suffix) = if largest >= 1e9 && self.step >= 1e7 {
            (1e9, "B")
        } else if largest >= 1e6 && self.step >= 1e4 {
            (1e6, "M")
        } else if largest >= 1e4 && self.step >= 100.0 {
            (1e3, "k")
        } else {
            (1.0, "")
        };
        let decimals = (-(self.step / divisor).log10() - 1e-9).ceil().max(0.0) as usize;
        let mut text = group(&format!("{:.*}", decimals.min(12), value / divisor));
        if !suffix.is_empty() && text.contains('.') {
            text = text.trim_end_matches('0').trim_end_matches('.').to_owned();
        }
        if value == 0.0 {
            return "0".into();
        }
        text + suffix
    }
}

/// Rounds a label interval up to 1, 2 or 5 times a power of ten.
pub(super) fn label_step(at_least: usize) -> usize {
    let mut base = 1usize;
    loop {
        for m in [1, 2, 5] {
            if base * m >= at_least {
                return base * m;
            }
        }
        base *= 10;
    }
}

/// The shortest text that round-trips `value`, with grouped thousands.
pub(super) fn exact_text(value: f32) -> String {
    let value = if value == 0.0 { 0.0 } else { value };
    group(&value.to_string())
}

/// Inserts commas between groups of three integer digits.
fn group(text: &str) -> String {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let (int, frac) = rest.split_at(rest.find('.').unwrap_or(rest.len()));
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out + frac
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_cover_the_data() {
        let s = Scale::new(3.0, 8.0, 4);
        assert_eq!(s.ticks, [3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let s = Scale::new(-950.0, 1250.0, 4);
        assert_eq!(s.ticks, [-1000.0, -500.0, 0.0, 500.0, 1000.0, 1500.0]);
        assert!(s.has_zero());
        assert!(!Scale::new(120.0, 180.0, 4).has_zero());
    }

    #[test]
    fn flat_and_empty_ranges_get_an_axis() {
        for (a, b) in [
            (0.0, 0.0),
            (5.0, 5.0),
            (f64::INFINITY, f64::NEG_INFINITY),
            (f64::from(f32::MIN), f64::from(f32::MAX)),
        ] {
            let s = Scale::new(a, b, 4);
            assert!(s.max > s.min);
            assert!(s.ticks.len() <= 12);
        }
    }

    #[test]
    fn label_steps_are_round() {
        assert_eq!([1, 2, 3, 7, 34].map(label_step), [1, 2, 5, 10, 50]);
    }

    #[test]
    fn numbers_are_formatted() {
        assert_eq!(exact_text(1234.5), "1,234.5");
        assert_eq!(exact_text(-95000.0), "-95,000");
        assert_eq!(exact_text(0.1), "0.1");
        assert_eq!(exact_text(-0.0), "0");
        let s = Scale::new(0.0, 1.0, 5);
        assert_eq!(s.tick_text(s.ticks[3]), "0.6");
        let s = Scale::new(0.0, 20000.0, 4);
        assert_eq!(s.tick_text(15000.0), "15k");
        let s = Scale::new(0.0, 10000.0, 5);
        assert_eq!(s.tick_text(2000.0), "2k");
        let s = Scale::new(0.0, 4000.0, 4);
        assert_eq!(s.tick_text(3000.0), "3,000");
    }
}
