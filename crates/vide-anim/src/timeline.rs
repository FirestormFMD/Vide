//! Combining clips in sequence or in parallel, with delay, repeat and stagger.

use std::time::Duration;

/// How a timeline repeats after one play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeat {
    /// Play once.
    #[default]
    Once,
    /// Play this many times, including the first.
    Count(u32),
    /// Repeat until cancelled.
    Forever,
}

/// Whether children of a timeline run one after another or together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimelineMode {
    /// One child after another.
    #[default]
    Sequence,
    /// All children from the same start time.
    Parallel,
}

/// Progress of a timeline at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineSample {
    /// Progress of a clip in `0.0..=1.0`. Nested timelines report overall progress.
    pub progress: f32,
    /// Whether every repeat has finished.
    pub finished: bool,
    /// Time inside the current iteration, after delay.
    pub local: Duration,
}

/// A clip or a group of clips.
///
/// ```
/// use std::time::Duration;
/// use vide_anim::{Timeline, TimelineMode};
///
/// let timeline = Timeline::sequence([
///     Timeline::clip(Duration::from_millis(100)),
///     Timeline::clip(Duration::from_millis(50)),
/// ]);
/// assert_eq!(timeline.iteration_duration(), Duration::from_millis(150));
/// let sample = timeline.sample(Duration::from_millis(100));
/// assert!(!sample.finished);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    delay: Duration,
    repeat: Repeat,
    mode: TimelineMode,
    clip: Option<Duration>,
    children: Vec<Timeline>,
}

impl Timeline {
    /// A clip that lasts `duration`.
    pub fn clip(duration: Duration) -> Self {
        Self {
            delay: Duration::ZERO,
            repeat: Repeat::Once,
            mode: TimelineMode::Sequence,
            clip: Some(duration),
            children: Vec::new(),
        }
    }

    /// Plays `children` one after another.
    pub fn sequence(children: impl IntoIterator<Item = Timeline>) -> Self {
        Self {
            delay: Duration::ZERO,
            repeat: Repeat::Once,
            mode: TimelineMode::Sequence,
            clip: None,
            children: children.into_iter().collect(),
        }
    }

    /// Plays `children` together.
    pub fn parallel(children: impl IntoIterator<Item = Timeline>) -> Self {
        Self {
            delay: Duration::ZERO,
            repeat: Repeat::Once,
            mode: TimelineMode::Parallel,
            clip: None,
            children: children.into_iter().collect(),
        }
    }

    /// Plays `children` in parallel, each delayed by `gap` after the previous.
    pub fn stagger(children: impl IntoIterator<Item = Timeline>, gap: Duration) -> Self {
        let children = children
            .into_iter()
            .enumerate()
            .map(|(i, child)| child.delay(gap.saturating_mul(i as u32)))
            .collect::<Vec<_>>();
        Self::parallel(children)
    }

    /// Waits before this timeline starts.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Repeats the timeline.
    pub fn repeat(mut self, repeat: Repeat) -> Self {
        self.repeat = match repeat {
            Repeat::Count(0) => Repeat::Once,
            other => other,
        };
        self
    }

    /// Duration of one iteration, including this timeline's delay.
    pub fn iteration_duration(&self) -> Duration {
        self.delay.saturating_add(self.body_duration())
    }

    fn body_duration(&self) -> Duration {
        if let Some(clip) = self.clip {
            return clip;
        }
        match self.mode {
            TimelineMode::Sequence => self.children.iter().fold(Duration::ZERO, |acc, child| {
                acc.saturating_add(child.iteration_duration())
            }),
            TimelineMode::Parallel => self
                .children
                .iter()
                .map(Timeline::iteration_duration)
                .max()
                .unwrap_or(Duration::ZERO),
        }
    }

    /// Returns `true` once this timeline's delay has elapsed.
    ///
    /// A zero delay counts as started at the first instant, including time zero.
    pub fn has_started(&self, elapsed: Duration) -> bool {
        let sample = self.sample(elapsed);
        if sample.finished {
            return true;
        }
        let iteration = self.iteration_duration();
        if iteration.is_zero() {
            return true;
        }
        self.local_elapsed(elapsed) >= self.delay
    }

    /// Returns `true` when child `index` should be running at `elapsed`.
    pub fn child_reached(&self, elapsed: Duration, index: usize) -> bool {
        if self.clip.is_some() || index >= self.children.len() {
            return false;
        }
        if self.sample(elapsed).finished {
            return true;
        }
        if !self.has_started(elapsed) {
            return false;
        }
        let local = self.sample(elapsed).local;
        match self.mode {
            TimelineMode::Sequence => {
                let mut start = Duration::ZERO;
                for (i, child) in self.children.iter().enumerate() {
                    if i == index {
                        return local >= start;
                    }
                    start = start.saturating_add(child.iteration_duration());
                }
                false
            }
            TimelineMode::Parallel => true,
        }
    }

    /// Which repeat is playing at `elapsed`. The first play is `0`.
    pub fn iteration_index(&self, elapsed: Duration) -> u32 {
        let iteration = self.iteration_duration();
        if iteration.is_zero() {
            return 0;
        }
        match self.repeat {
            Repeat::Once => 0,
            Repeat::Count(_) | Repeat::Forever => {
                (elapsed.as_nanos() / iteration.as_nanos()) as u32
            }
        }
    }

    fn local_elapsed(&self, elapsed: Duration) -> Duration {
        let iteration = self.iteration_duration();
        if iteration.is_zero() {
            return Duration::ZERO;
        }
        match self.repeat {
            Repeat::Once => {
                if elapsed >= iteration {
                    iteration
                } else {
                    elapsed
                }
            }
            Repeat::Count(n) => {
                let total = iteration.saturating_mul(n);
                if elapsed >= total {
                    iteration
                } else {
                    Duration::from_nanos((elapsed.as_nanos() % iteration.as_nanos()) as u64)
                }
            }
            Repeat::Forever => {
                Duration::from_nanos((elapsed.as_nanos() % iteration.as_nanos()) as u64)
            }
        }
    }

    /// Samples this timeline at `elapsed` from its start.
    pub fn sample(&self, elapsed: Duration) -> TimelineSample {
        let iteration = self.iteration_duration();
        if iteration.is_zero() {
            return TimelineSample {
                progress: 1.0,
                finished: !matches!(self.repeat, Repeat::Forever),
                local: Duration::ZERO,
            };
        }
        let local_elapsed = self.local_elapsed(elapsed);
        let finished = match self.repeat {
            Repeat::Once => elapsed >= iteration,
            Repeat::Count(n) => elapsed >= iteration.saturating_mul(n),
            Repeat::Forever => false,
        };
        if local_elapsed < self.delay {
            return TimelineSample {
                progress: 0.0,
                finished: false,
                local: Duration::ZERO,
            };
        }
        let local = local_elapsed.saturating_sub(self.delay);
        let body = self.body_duration();
        let progress = if body.is_zero() {
            1.0
        } else {
            (local.as_secs_f32() / body.as_secs_f32()).clamp(0.0, 1.0)
        };
        TimelineSample {
            progress,
            finished,
            local,
        }
    }

    /// Samples a child clip by index after applying sequence or parallel timing.
    ///
    /// Returns `None` if `index` is out of range or this timeline is a clip.
    pub fn sample_child(&self, elapsed: Duration, index: usize) -> Option<TimelineSample> {
        if self.clip.is_some() || index >= self.children.len() {
            return None;
        }
        let sample = self.sample(elapsed);
        if sample.local.is_zero() && elapsed < self.delay && !sample.finished {
            return Some(TimelineSample {
                progress: 0.0,
                finished: false,
                local: Duration::ZERO,
            });
        }
        let local = if sample.finished {
            self.body_duration()
        } else {
            sample.local
        };
        match self.mode {
            TimelineMode::Sequence => {
                let mut start = Duration::ZERO;
                for (i, child) in self.children.iter().enumerate() {
                    let dur = child.iteration_duration();
                    if i == index {
                        let child_elapsed = local.saturating_sub(start);
                        return Some(child.sample(child_elapsed));
                    }
                    start = start.saturating_add(dur);
                }
                None
            }
            TimelineMode::Parallel => Some(self.children[index].sample(local)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_advances_in_order() {
        let timeline = Timeline::sequence([
            Timeline::clip(Duration::from_millis(100)),
            Timeline::clip(Duration::from_millis(100)),
        ]);
        let first = timeline.sample_child(Duration::from_millis(50), 0).unwrap();
        assert!((first.progress - 0.5).abs() < 0.01);
        let second = timeline.sample_child(Duration::from_millis(50), 1).unwrap();
        assert_eq!(second.progress, 0.0);
        let later = timeline
            .sample_child(Duration::from_millis(150), 1)
            .unwrap();
        assert!((later.progress - 0.5).abs() < 0.01);
    }

    #[test]
    fn stagger_delays_later_children() {
        let timeline = Timeline::stagger(
            [
                Timeline::clip(Duration::from_millis(100)),
                Timeline::clip(Duration::from_millis(100)),
            ],
            Duration::from_millis(40),
        );
        let second = timeline.sample_child(Duration::from_millis(20), 1).unwrap();
        assert_eq!(second.progress, 0.0);
        let second = timeline.sample_child(Duration::from_millis(90), 1).unwrap();
        assert!(second.progress > 0.4);
    }

    #[test]
    fn first_child_starts_at_time_zero() {
        let timeline = Timeline::sequence([
            Timeline::clip(Duration::from_millis(100)),
            Timeline::clip(Duration::from_millis(100)),
        ]);
        assert!(timeline.has_started(Duration::ZERO));
        assert!(timeline.child_reached(Duration::ZERO, 0));
        assert!(!timeline.child_reached(Duration::ZERO, 1));
        assert!(timeline.child_reached(Duration::from_millis(100), 1));
    }
}
