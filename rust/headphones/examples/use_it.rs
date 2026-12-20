// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Protects the ears as an M475A does: the soft start, then the limiter at the CEILING.
use wbs_headphones::{knob_decibels, ramp_decibels, Limiter};

fn main() {
    let knob = knob_decibels(1.0).expect("not off"); // the level wheel at full: 0 decibels
    let ceiling = 10f32.powf(-12.0 / 20.0); // CEILING -12 dBFS (decibels relative to full scale)
    let mut limiter = Limiter::new();
    for second in 0..=3 {
        let gain = 10f64.powf(ramp_decibels(second as f64, knob) / 20.0) as f32;
        let (mut left, mut right) = (gain, -gain); // a full-scale sample
        limiter.frame(&mut left, &mut right, ceiling);
        assert!(left.abs() <= ceiling && right.abs() <= ceiling);
        println!("{second} s: {left:.3} {right:.3}");
    }
}
