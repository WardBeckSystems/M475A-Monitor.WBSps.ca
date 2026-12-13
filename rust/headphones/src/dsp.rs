// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The audio protection of a feed: the fade-in (soft start) and the peak limiter.
//!
//! Why a separate file: this is DSP with no I/O, so the tests check it alone. watch.rs (the feed threads) uses it.

use super::{RAMP_S, RATE, SAFE_DB};

/// Gives the gain of a feed `t` seconds after it started, in dB: SAFE_DB fades up to the knob in RAMP_S.
///
/// Why: the soft start protects the ears when a feed starts or its source comes back.
pub fn ramp_db(t: f64, knob: f64) -> f64 {
    if knob <= SAFE_DB || t >= RAMP_S {
        return knob;
    }
    SAFE_DB + (knob - SAFE_DB) * (t / RAMP_S).clamp(0.0, 1.0)
}

/// A peak limiter: instant attack, approx. 150 ms release, then a hard clamp at the ceiling.
///
/// Why: nothing louder than the ceiling must reach the ears.
pub struct Limiter {
    env: f32,
    release: f32,
}

impl Limiter {
    /// Makes a limiter at unity gain. Why: each feed has its own.
    pub fn new() -> Self {
        Limiter { env: 1.0, release: (1.0 - (-1.0 / (0.15 * RATE as f32)).exp()) }
    }
    /// Limits one stereo frame in place to `ceil` (linear). Why: the feed calls it for each frame.
    pub fn frame(&mut self, l: &mut f32, r: &mut f32, ceil: f32) {
        let peak = l.abs().max(r.abs());
        let want = if peak > ceil { ceil / peak } else { 1.0 };
        self.env = if want < self.env { want } else { self.env + (want - self.env) * self.release };
        *l = (*l * self.env).clamp(-ceil, ceil);
        *r = (*r * self.env).clamp(-ceil, ceil);
    }
}

/// The same as `Limiter::new`.
impl Default for Limiter {
    fn default() -> Self {
        Self::new()
    }
}
