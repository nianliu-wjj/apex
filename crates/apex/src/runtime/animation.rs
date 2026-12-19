use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use thiserror::Error;

pub(super) const MIN_TIMELINE_MS: f64 = 1.0e-7;

pub(super) fn round_milliseconds(value: f64) -> f64 {
    let scaled = value * 1.0e7;
    if !scaled.is_finite() {
        return value;
    }
    let floor = scaled.floor();
    (if scaled - floor < 0.5 {
        floor
    } else {
        floor + 1.0
    }) / 1.0e7
}

pub(super) fn round_time(value: f64) -> f64 {
    if value.abs() < MIN_TIMELINE_MS {
        value
    } else {
        round_milliseconds(value)
    }
}

pub(super) fn clock_duration(milliseconds: f64) -> Result<Duration, AnimationError> {
    if !milliseconds.is_finite() {
        return Err(AnimationError::Duration);
    }
    Duration::try_from_secs_f64(milliseconds.max(0.0) / 1_000.0)
        .map_err(|_| AnimationError::Duration)
}

/// A monotonic timestamp source. Use the same source throughout a playback session.
pub trait Clock {
    /// Reads the current timestamp.
    fn now(&self) -> Instant;
}

/// Monotonic host clock used by the desktop frame loop.
#[derive(Default, Debug, Clone, Copy)]
pub struct RealClock;

impl Clock for RealClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Deterministic clock advanced explicitly by headless clients.
#[derive(Debug, Clone, Copy)]
pub struct ManualClock(Instant);

impl ManualClock {
    /// Starts at the given instant without reading wall time.
    #[must_use]
    pub const fn new(start: Instant) -> Self {
        Self(start)
    }

    /// Advances the clock; overflow leaves the clock unchanged.
    /// # Errors
    /// Returns an error if the resulting instant cannot be represented on this platform.
    pub fn advance(&mut self, delta: Duration) -> Result<(), AnimationError> {
        self.0 = self.0.checked_add(delta).ok_or(AnimationError::Clock)?;
        Ok(())
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.0
    }
}

/// Invalid parameters for a deterministic animation.
#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnimationError {
    /// Time is outside the platform monotonic clock's range.
    #[error("Animation timestamp is outside the platform clock range.")]
    Clock,
    /// Keyframes are not finite and strictly ordered from time zero.
    #[error("A track needs finite keyframes in strictly increasing order from time zero.")]
    Keyframes,
    /// Track end time cannot be represented.
    #[error("Track offset and duration exceed the representable timeline.")]
    Duration,
    /// A track refers to a timeline label that has not been set.
    #[error("Unknown timeline label.")]
    Label,
    /// Physical parameters cannot be used for a stable spring.
    #[error("Spring frequency, damping or initial velocity is outside the supported range.")]
    Spring,
    /// Playback rate must be positive and finite.
    #[error("Playback rate must be in 0.001..=1000; use reverse to change direction.")]
    Rate,
}

/// Closed-form, unit-distance spring response with a configurable starting velocity.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    frequency: f64,
    damping: f64,
    velocity: f64,
}

impl Spring {
    /// Creates a spring from angular frequency (rad/s), damping ratio and starting velocity
    /// (fraction of the trip per second). Use [`Self::sample`] for arbitrary frame intervals.
    /// # Errors
    /// Rejects values outside `0.001..=10000` rad/s, `0..=1000` damping and `-10000..=10000` velocity.
    pub fn new(frequency: f64, damping: f64, velocity: f64) -> Result<Self, AnimationError> {
        if !(0.001..=10_000.0).contains(&frequency)
            || !(0.0..=1_000.0).contains(&damping)
            || !(-10_000.0..=10_000.0).contains(&velocity)
        {
            return Err(AnimationError::Spring);
        }
        Ok(Self {
            frequency,
            damping,
            velocity,
        })
    }

    /// Samples displacement at elapsed monotonic time. Underdamped springs may overshoot 1.
    #[must_use]
    pub fn sample(self, elapsed: Duration) -> f64 {
        let t = elapsed.as_secs_f64();
        let w = self.frequency;
        let z = self.damping;
        let a = z * w;
        if (z - 1.0).abs() <= 1.0e-6 {
            1.0 + (-w * t).exp() * (-1.0 + (self.velocity - w) * t)
        } else if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let (sin, cos) = (wd * t).sin_cos();
            1.0 + (-a * t).exp() * (-cos + ((self.velocity - a) / wd) * sin)
        } else {
            let sum = z + (z * z - 1.0).sqrt();
            let slow = -w / sum;
            let fast = -w * sum;
            let c = (self.velocity + fast) / (slow - fast);
            1.0 + c * (slow * t).exp() - (1.0 + c) * (fast * t).exp()
        }
    }
}

/// Interpolation applied between each pair of scalar keyframes.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub enum Easing {
    /// Constant velocity interpolation.
    #[default]
    Linear,
    /// Smoothstep acceleration and deceleration.
    Smooth,
    /// Sine ease-in and ease-out.
    InOutSine,
    /// Cubic deceleration.
    OutCubic,
    /// Physical response until the next keyframe, where the authored final value is reached.
    Spring(Spring),
}

impl Easing {
    pub(crate) fn sample(self, t: f64, elapsed: Duration) -> f64 {
        match self {
            Easing::Linear => t,
            Easing::Smooth => t * t * (3.0 - 2.0 * t),
            Easing::InOutSine => (1.0 - (std::f64::consts::PI * t).cos()) * 0.5,
            Easing::OutCubic => 1.0 - (1.0 - t).powi(3),
            Easing::Spring(spring) => spring.sample(elapsed),
        }
    }
}

/// An offset scalar track. Samples hold the nearest endpoint outside the track.
#[derive(Debug, Clone)]
pub struct Track {
    end: Duration,
    end_ms: f64,
    easing: Easing,
    timing: TrackTiming,
}

#[derive(Debug, Clone)]
enum TrackTiming {
    Native {
        offset: Duration,
        frames: Vec<(Duration, f32)>,
    },
    Milliseconds {
        offset: f64,
        frames: Vec<(f64, f32)>,
    },
}

impl Track {
    /// Builds a track from times relative to `offset` and corresponding values.
    /// # Errors
    /// Rejects empty, unordered, duplicated or non-finite keyframes and an overflowing end time.
    pub fn new(
        offset: Duration,
        frames: impl IntoIterator<Item = (Duration, f32)>,
        easing: Easing,
    ) -> Result<Self, AnimationError> {
        let frames: Vec<_> = frames.into_iter().collect();
        let &(last, _) = frames.last().ok_or(AnimationError::Keyframes)?;
        if frames.first().is_none_or(|&(time, _)| !time.is_zero())
            || frames.iter().any(|&(_, value)| !value.is_finite())
            || frames.windows(2).any(|pair| pair[0].0 >= pair[1].0)
        {
            return Err(AnimationError::Keyframes);
        }
        let end = offset.checked_add(last).ok_or(AnimationError::Duration)?;
        Ok(Self {
            end,
            end_ms: end.as_secs_f64() * 1_000.0,
            easing,
            timing: TrackTiming::Native { offset, frames },
        })
    }

    /// Builds an authored track with signed offsets and fractional millisecond keyframes.
    /// The monotonic playback clock still uses [`Duration`]; authored times retain their precision.
    ///
    /// # Errors
    /// Rejects non-finite times, invalid keyframes, or a span/end outside the playback clock's range.
    pub fn from_milliseconds(
        offset: f64,
        frames: impl IntoIterator<Item = (f64, f32)>,
        easing: Easing,
    ) -> Result<Self, AnimationError> {
        let frames: Vec<_> = frames.into_iter().collect();
        let &(last, _) = frames.last().ok_or(AnimationError::Keyframes)?;
        if frames.first().is_none_or(|&(time, _)| time != 0.0)
            || frames
                .iter()
                .any(|&(time, value)| !time.is_finite() || !value.is_finite())
            || frames.windows(2).any(|pair| pair[0].0 >= pair[1].0)
        {
            return Err(AnimationError::Keyframes);
        }
        let end_ms = offset + last;
        if !offset.is_finite() || !end_ms.is_finite() {
            return Err(AnimationError::Duration);
        }
        clock_duration(offset.abs())?;
        clock_duration(last)?;
        let end = clock_duration(end_ms)?;
        Ok(Self {
            end,
            end_ms,
            easing,
            timing: TrackTiming::Milliseconds { offset, frames },
        })
    }

    /// Signed authored offset in milliseconds; native tracks convert their clock timestamp.
    #[must_use]
    pub fn offset_milliseconds(&self) -> f64 {
        match &self.timing {
            TrackTiming::Native { offset, .. } => offset.as_secs_f64() * 1_000.0,
            TrackTiming::Milliseconds { offset, .. } => *offset,
        }
    }

    /// Authored keyframe span in milliseconds.
    #[must_use]
    pub fn duration_milliseconds(&self) -> f64 {
        match &self.timing {
            TrackTiming::Native { frames, .. } => frames
                .last()
                .map_or(0.0, |(time, _)| time.as_secs_f64() * 1_000.0),
            TrackTiming::Milliseconds { frames, .. } => {
                frames.last().map_or(0.0, |(time, _)| *time)
            }
        }
    }

    fn sample(&self, at: Duration) -> Option<f32> {
        let TrackTiming::Native { offset, frames } = &self.timing else {
            return self.sample_milliseconds(at.as_secs_f64() * 1_000.0);
        };
        let time = at.saturating_sub(*offset);
        let next = frames.partition_point(|&(timepoint, _)| timepoint <= time);
        let &(start, from) = frames.get(next.checked_sub(1)?)?;
        let Some(&(end, to)) = frames.get(next) else {
            return Some(from);
        };
        let elapsed = time - start;
        let t = elapsed.as_secs_f64() / (end - start).as_secs_f64();
        let fraction = self.easing.sample(t, elapsed);
        let value = f64::from(from) + (f64::from(to) - f64::from(from)) * fraction;
        Some(value.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32)
    }

    fn sample_milliseconds(&self, at: f64) -> Option<f32> {
        if !at.is_finite() {
            return None;
        }
        let TrackTiming::Milliseconds { offset, frames } = &self.timing else {
            return Duration::try_from_secs_f64(at.max(0.0) / 1_000.0)
                .ok()
                .and_then(|at| self.sample(at));
        };
        let time = (at - offset).max(0.0);
        let next = frames.partition_point(|&(timepoint, _)| timepoint <= time);
        let &(start, from) = frames.get(next.checked_sub(1)?)?;
        let Some(&(end, to)) = frames.get(next) else {
            return Some(from);
        };
        let elapsed = time - start;
        let t = elapsed / (end - start);
        let elapsed = Duration::try_from_secs_f64(elapsed / 1_000.0).ok()?;
        let fraction = self.easing.sample(t, elapsed);
        let value = f64::from(from) + (f64::from(to) - f64::from(from)) * fraction;
        Some(value.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32)
    }
}

/// Tracks sampled from one timeline position rather than chained completion callbacks.
#[derive(Debug, Default, Clone)]
pub struct Timeline {
    tracks: Vec<Track>,
    labels: BTreeMap<String, Duration>,
    duration: Duration,
    duration_ms: f64,
}

impl Timeline {
    /// Arranges tracks in insertion order, with independent relative offsets.
    #[must_use]
    pub fn new(tracks: impl IntoIterator<Item = Track>) -> Self {
        let tracks: Vec<_> = tracks.into_iter().collect();
        let mut duration = tracks
            .iter()
            .map(|track| track.end)
            .max()
            .unwrap_or_default();
        let mut duration_ms = tracks.iter().map(|track| track.end_ms).fold(0.0, f64::max);
        if tracks
            .iter()
            .any(|track| matches!(track.timing, TrackTiming::Milliseconds { .. }))
        {
            duration_ms = round_time(duration_ms);
            if duration_ms == 0.0 {
                duration_ms = MIN_TIMELINE_MS;
            }
            if tracks
                .iter()
                .all(|track| matches!(track.timing, TrackTiming::Milliseconds { .. }))
                && let Ok(authored_duration) = clock_duration(duration_ms)
            {
                duration = authored_duration;
            }
        }
        Self {
            tracks,
            labels: BTreeMap::new(),
            duration,
            duration_ms,
        }
    }

    /// Names a position on the timeline, replacing any previous position with that name.
    pub fn set_label(&mut self, name: impl Into<String>, time: Duration) {
        self.labels.insert(name.into(), time);
    }

    /// Adds a track starting `delay` after the named position and returns its track index.
    ///
    /// # Errors
    /// Rejects an unknown label, overflowing time, or invalid keyframes.
    pub fn push_after(
        &mut self,
        name: &str,
        delay: Duration,
        frames: impl IntoIterator<Item = (Duration, f32)>,
        easing: Easing,
    ) -> Result<usize, AnimationError> {
        let label = self.labels.get(name).ok_or(AnimationError::Label)?;
        let offset = label.checked_add(delay).ok_or(AnimationError::Duration)?;
        let track = Track::new(offset, frames, easing)?;
        self.duration = self.duration.max(track.end);
        self.duration_ms = self.duration_ms.max(track.end_ms);
        self.tracks.push(track);
        Ok(self.tracks.len() - 1)
    }

    /// End time of the last track.
    #[must_use]
    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// Authored end time in milliseconds, including precision below the clock's nanosecond unit.
    #[must_use]
    pub const fn duration_milliseconds(&self) -> f64 {
        self.duration_ms
    }

    /// Samples the indexed track, returning `None` if it does not exist.
    #[must_use]
    pub fn sample(&self, track: usize, time: Duration) -> Option<f32> {
        let track = self.tracks.get(track)?;
        if !self.duration.is_zero()
            && time == self.duration
            && matches!(track.timing, TrackTiming::Milliseconds { .. })
        {
            // The clock end can round down by a fraction of a nanosecond; finish at the authored end.
            track.sample_milliseconds(self.duration_ms)
        } else {
            track.sample(time)
        }
    }

    /// Samples an indexed track at an authored signed, fractional millisecond position.
    #[must_use]
    pub fn sample_milliseconds(&self, track: usize, time: f64) -> Option<f32> {
        self.tracks.get(track)?.sample_milliseconds(time)
    }

    /// Signed authored offset of an indexed track, without conversion to the playback clock.
    #[must_use]
    pub fn track_offset_milliseconds(&self, track: usize) -> Option<f64> {
        self.tracks.get(track).map(Track::offset_milliseconds)
    }

    /// Authored keyframe span of an indexed track in milliseconds.
    #[must_use]
    pub fn track_duration_milliseconds(&self, track: usize) -> Option<f64> {
        self.tracks.get(track).map(Track::duration_milliseconds)
    }

    pub(super) fn set_authored_duration(
        &mut self,
        milliseconds: f64,
    ) -> Result<(), AnimationError> {
        self.duration = clock_duration(milliseconds)?;
        self.duration_ms = milliseconds;
        Ok(())
    }
}

/// Playback of a timeline with one position, direction and speed. Missed ticks do not accumulate.
#[derive(Debug)]
pub struct Player {
    timeline: Timeline,
    playback_duration: Duration,
    yoyo: bool,
    position: Duration,
    anchor: Option<(Instant, Duration)>,
    sampled_at: Option<Instant>,
    rate: f64,
    reversed: bool,
}

impl Player {
    /// Creates a paused player at zero; starting an animation is explicit.
    #[must_use]
    pub const fn new(timeline: Timeline) -> Self {
        Self {
            playback_duration: timeline.duration(),
            timeline,
            yoyo: false,
            position: Duration::ZERO,
            anchor: None,
            sampled_at: None,
            rate: 1.0,
            reversed: false,
        }
    }

    /// Creates a player for `cycles` traversals, reversing every other traversal if `yoyo`.
    ///
    /// # Errors
    /// Rejects a repeated timeline whose total duration would overflow.
    pub fn repeating(
        timeline: Timeline,
        cycles: NonZeroU32,
        yoyo: bool,
    ) -> Result<Self, AnimationError> {
        let playback_duration = timeline
            .duration()
            .checked_mul(cycles.get())
            .ok_or(AnimationError::Duration)?;
        Ok(Self {
            playback_duration,
            yoyo,
            ..Self::new(timeline)
        })
    }

    /// Starts or resumes playback unless already at the terminal position.
    pub fn play(&mut self, now: Instant) {
        let now = self.monotonic(now);
        if !self.at_end() {
            self.anchor.get_or_insert((now, self.position));
        }
    }

    /// Advances to `now`, then suspends playback without changing the position further.
    pub fn pause(&mut self, now: Instant) {
        self.tick(now);
        self.anchor = None;
    }

    /// Reverses at the current position; a paused playback remains paused.
    pub fn reverse(&mut self, now: Instant) {
        let now = self.monotonic(now);
        let was_running = self.is_running();
        self.tick(now);
        self.reversed = !self.reversed;
        self.anchor = (was_running && !self.at_end()).then_some((now, self.position));
    }

    /// Seeks in the full playback span, including repeats. Seeking to the terminal position stops playback.
    pub fn seek(&mut self, now: Instant, position: Duration) {
        let now = self.monotonic(now);
        self.position = position.min(self.playback_duration);
        self.anchor = (self.is_running() && !self.at_end()).then_some((now, self.position));
    }

    /// Samples at the current rate up to `now`, then changes the rate without a position jump.
    /// # Errors
    /// Rejects rates outside `0.001..=1000` without changing playback.
    pub fn set_rate(&mut self, now: Instant, rate: f64) -> Result<(), AnimationError> {
        if !(0.001..=1_000.0).contains(&rate) {
            return Err(AnimationError::Rate);
        }
        let now = self.monotonic(now);
        self.tick(now);
        self.anchor = self.anchor.map(|_| (now, self.position));
        self.rate = rate;
        Ok(())
    }

    /// Samples the real elapsed time, returning the offset used for all tracks.
    pub fn tick(&mut self, now: Instant) -> Duration {
        let now = self.monotonic(now);
        if let Some((at, start)) = self.anchor
            && now > at
        {
            let elapsed = (now - at).as_secs_f64() * self.rate;
            let delta = Duration::try_from_secs_f64(elapsed).unwrap_or(Duration::MAX);
            self.position = if self.reversed {
                start.saturating_sub(delta)
            } else {
                start.saturating_add(delta).min(self.playback_duration)
            };
            if self.at_end() {
                self.anchor = None;
            }
        }
        self.track_position()
    }

    /// Samples a track at the current playback position.
    #[must_use]
    pub fn sample(&self, track: usize) -> Option<f32> {
        self.timeline.sample(track, self.track_position())
    }

    /// Whether another frame may change the current playback position.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.anchor.is_some()
    }

    fn monotonic(&mut self, now: Instant) -> Instant {
        let now = self.sampled_at.map_or(now, |previous| previous.max(now));
        self.sampled_at = Some(now);
        now
    }

    fn track_position(&self) -> Duration {
        let period = self.timeline.duration().as_nanos();
        if period == 0 || self.playback_duration == self.timeline.duration() {
            return self.position;
        }
        let elapsed = self.position.as_nanos();
        let cycle = if self.position == self.playback_duration {
            (elapsed - 1) / period
        } else {
            elapsed / period
        };
        let time = elapsed - cycle * period;
        let local = if self.yoyo && cycle % 2 == 1 {
            period - time
        } else {
            time
        };
        Duration::new(
            (local / 1_000_000_000) as u64,
            (local % 1_000_000_000) as u32,
        )
    }

    fn at_end(&self) -> bool {
        if self.reversed {
            self.position.is_zero()
        } else {
            self.position == self.playback_duration
        }
    }
}

/// Returns the delay for an item in a staggered sequence, saturating on overflow.
#[must_use]
pub const fn stagger(index: u32, interval: Duration) -> Duration {
    interval.saturating_mul(index)
}
