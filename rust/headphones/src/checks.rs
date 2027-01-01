// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The listening checks of an M475A: MONO, CUT L, CUT R and the polarity of the right side, and the key NORMAL that
//! clears them (XTM (Ward-Beck XTM console) issue 436).
//!
//! Why a separate file: the checks are one small matrix of four gains with no input or output, so the tests check
//! each of the 16 combinations alone. watch.rs (the feed threads) glides to the matrix; lib.rs applies NORMAL.
//!
//! A check is for a moment: the Tap never saves CUT L, CUT R or the polarity, so a restart is normal again.

use super::dsp::GainGlide;
use super::Settings;

/// The matrix of no check: left to left, right to right.
pub const NORMAL_MATRIX: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// Gives the gains of the checks of an M475A: [left out from left in, left out from right in, right out from left
/// in, right out from right in].
///
/// The order is the order of a monitor section: the polarity of the right input first, then MONO (half of left +
/// right on both sides; with the polarity turned, the difference), then the cuts of the two outputs.
///
/// Why: the feed applies one matrix for each frame, so each combination of the four keys is one set of gains.
pub fn check_matrix(settings: &Settings) -> [f32; 4] {
    let right_sign = if settings.invert_right { -1.0 } else { 1.0 };
    let mut matrix = if settings.mono { [0.5, 0.5 * right_sign, 0.5, 0.5 * right_sign] } else { [1.0, 0.0, 0.0, right_sign] };
    if settings.cut_left {
        (matrix[0], matrix[1]) = (0.0, 0.0);
    }
    if settings.cut_right {
        (matrix[2], matrix[3]) = (0.0, 0.0);
    }
    matrix
}

/// Tells if a check is on: MONO, CUT L, CUT R or the polarity of the right side.
///
/// Why: NORMAL is lit then, and the footer of the console shows the mark CHECK.
pub fn any_check(settings: &Settings) -> bool {
    settings.mono || settings.cut_left || settings.cut_right || settings.invert_right
}

/// Clears MONO and the checks. It never changes DIM, MUTE, the level or the input.
///
/// Why: one key brings each check back to normal (the issue's "done when").
pub fn normal(settings: &mut Settings) {
    (settings.mono, settings.cut_left, settings.cut_right, settings.invert_right) = (false, false, false, false);
}

/// The check matrix of a feed, gliding to each new set of gains in 10 milliseconds.
///
/// Why: a check that changes between two samples is a click, as DIM was (XTM issue 437).
pub struct MatrixGlide {
    gains: [GainGlide; 4],
}

impl MatrixGlide {
    /// Makes a matrix that rests at `matrix`. Why: each feed has its own.
    pub fn new(matrix: [f32; 4]) -> Self {
        MatrixGlide { gains: matrix.map(GainGlide::new) }
    }
    /// Sets the matrix to reach in 10 milliseconds. Why: the feed calls it one time for each block.
    pub fn toward(&mut self, matrix: [f32; 4]) {
        for (gain, target) in self.gains.iter_mut().zip(matrix) {
            gain.toward(target);
        }
    }
    /// Gives one stereo frame through the matrix, and moves the matrix one step. Why: the feed calls it for each frame.
    pub fn frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let [left_left, left_right, right_left, right_right] = [self.gains[0].next_gain(), self.gains[1].next_gain(), self.gains[2].next_gain(), self.gains[3].next_gain()];
        (left * left_left + right * left_right, left * right_left + right * right_right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives the settings of one of the 16 combinations: bit 0 MONO, bit 1 CUT L, bit 2 CUT R, bit 3 the polarity.
    fn combination(bits: u8) -> Settings {
        Settings { mono: bits & 1 != 0, cut_left: bits & 2 != 0, cut_right: bits & 4 != 0, invert_right: bits & 8 != 0, ..Settings::default() }
    }

    #[test]
    fn all_sixteen_combinations_give_the_expected_sound() {
        let (left, right) = (0.6f32, -0.2f32);
        for bits in 0..16u8 {
            let settings = combination(bits);
            let matrix = check_matrix(&settings);
            let (left_out, right_out) = (left * matrix[0] + right * matrix[1], left * matrix[2] + right * matrix[3]);
            // The same sum, written the long way: polarity, then MONO, then the cuts.
            let turned = if settings.invert_right { -right } else { right };
            let (mut left_want, mut right_want) = if settings.mono { (0.5 * (left + turned), 0.5 * (left + turned)) } else { (left, turned) };
            if settings.cut_left {
                left_want = 0.0;
            }
            if settings.cut_right {
                right_want = 0.0;
            }
            assert!((left_out - left_want).abs() < 1e-6 && (right_out - right_want).abs() < 1e-6, "combination {bits:04b}");
            assert_eq!(any_check(&settings), bits != 0, "combination {bits:04b}");
        }
        assert_eq!(check_matrix(&Settings::default()), NORMAL_MATRIX);
    }

    #[test]
    fn mono_with_the_polarity_turned_is_the_difference() {
        let matrix = check_matrix(&combination(1 | 8));
        // The same signal on both sides cancels: only what differs between left and right is heard.
        assert_eq!(0.5 * matrix[0] + 0.5 * matrix[1], 0.0);
    }

    #[test]
    fn normal_clears_each_check_and_leaves_each_sample_the_same() {
        for bits in 0..16u8 {
            let mut settings = Settings { dim: true, mute: true, level: 0.3, ..combination(bits) };
            normal(&mut settings);
            assert!(!any_check(&settings));
            assert_eq!((settings.dim, settings.mute, settings.level), (true, true, 0.3), "NORMAL never changes DIM, MUTE or the level");
            let mut glide = MatrixGlide::new(check_matrix(&settings));
            for sample in [0.9f32, -0.4, 0.0, 1e-3] {
                assert_eq!(glide.frame(sample, -sample), (sample, -sample), "after NORMAL each sample passes as it is");
            }
        }
    }

    #[test]
    fn a_check_glides_in_and_out() {
        let mut glide = MatrixGlide::new(NORMAL_MATRIX);
        glide.toward(check_matrix(&combination(2)));
        let first = glide.frame(1.0, 1.0).0;
        assert!(first < 1.0 && first > 0.99, "CUT L does not jump: the first frame is {first}");
        let last = (0..480).map(|_| glide.frame(1.0, 1.0)).last().unwrap();
        assert_eq!(last, (0.0, 1.0), "after 10 milliseconds the left side is cut and the right is as it was");
    }
}
