// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio protection of a feed: the fade-in (soft start) and the peak limiter.
//!
//! Why a separate file: this is DSP (Digital Signal Processing) with no input or output, so the tests check it alone. watch.rs (the feed threads) uses it.

use super::{RAMP_SECONDS, RATE, SAFE_DECIBELS};

/// Gives the gain of a feed `elapsed_seconds` after it started, in decibels: SAFE_DECIBELS fades up to the knob in RAMP_SECONDS.
///
/// Why: the soft start protects the ears when a feed starts or its source comes back.
pub fn ramp_decibels(elapsed_seconds: f64, knob: f64) -> f64 {
    if knob <= SAFE_DECIBELS || elapsed_seconds >= RAMP_SECONDS {
        return knob;
    }
    SAFE_DECIBELS + (knob - SAFE_DECIBELS) * (elapsed_seconds / RAMP_SECONDS).clamp(0.0, 1.0)
}

/// A peak limiter: instant attack, about 150 milliseconds of release, then a hard clamp at the ceiling.
///
/// Why: nothing louder than the ceiling must reach the ears.
pub struct Limiter {
    envelope: f32,
    release: f32,
}

impl Limiter {
    /// Makes a limiter at unity gain. Why: each feed has its own.
    pub fn new() -> Self {
        Limiter { envelope: 1.0, release: (1.0 - (-1.0 / (0.15 * RATE as f32)).exp()) }
    }
    /// Limits one stereo frame in place to `ceiling` (linear). Why: the feed calls it for each frame.
    pub fn frame(&mut self, left: &mut f32, right: &mut f32, ceiling: f32) {
        let peak = left.abs().max(right.abs());
        let want = if peak > ceiling { ceiling / peak } else { 1.0 };
        self.envelope = if want < self.envelope { want } else { self.envelope + (want - self.envelope) * self.release };
        *left = (*left * self.envelope).clamp(-ceiling, ceiling);
        *right = (*right * self.envelope).clamp(-ceiling, ceiling);
    }
}

/// The same as `Limiter::new`.
impl Default for Limiter {
    fn default() -> Self {
        Self::new()
    }
}
