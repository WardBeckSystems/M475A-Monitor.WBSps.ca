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

/// The time of a gain glide, in seconds. Why: 10 milliseconds is too short to hear as a fade and long enough for no click.
pub const GLIDE_SECONDS: f32 = 0.01;

/// A gain that moves to its target in GLIDE_SECONDS, one small step for each frame.
///
/// Why: DIM, MUTE and the level changed the gain of a feed between two samples (a jump of 20 decibels for DIM), and
/// a jump is a click (XTM (Ward-Beck XTM console) issue 437).
pub struct GainGlide {
    present: f32,
    target: f32,
    step: f32,
}

impl GainGlide {
    /// Makes a glide that rests at `gain`. Why: each feed has its own.
    pub fn new(gain: f32) -> Self {
        GainGlide { present: gain, target: gain, step: 0.0 }
    }
    /// Sets the gain to reach in GLIDE_SECONDS from now. The same target again changes nothing, so a glide that is
    /// under way keeps its pace. Why: the feed calls it one time for each block.
    pub fn toward(&mut self, target: f32) {
        if target != self.target {
            self.target = target;
            self.step = (target - self.present) / (GLIDE_SECONDS * RATE as f32);
        }
    }
    /// Sets the gain at once. Why: a new soft start goes down to the safe level; a glide would be too loud for 10 milliseconds.
    pub fn jump(&mut self, target: f32) {
        (self.present, self.target, self.step) = (target, target, 0.0);
    }
    /// Gives the gain of the next frame, one step nearer the target and never past it. Why: the feed calls it for each frame.
    pub fn next_gain(&mut self) -> f32 {
        if self.present != self.target {
            let moved = self.present + self.step;
            let passed = (self.step >= 0.0 && moved >= self.target) || (self.step < 0.0 && moved <= self.target);
            self.present = if passed { self.target } else { moved };
        }
        self.present
    }
    /// Gives the gain now, and moves nothing. Why: a change of source waits until the old one is faded out.
    pub fn present(&self) -> f32 {
        self.present
    }
    /// Gives the largest change of the gain between two frames, for a glide over `distance`. Why: the tests check that no frame moves more.
    pub fn largest_step(distance: f32) -> f32 {
        distance.abs() / (GLIDE_SECONDS * RATE as f32)
    }
}
