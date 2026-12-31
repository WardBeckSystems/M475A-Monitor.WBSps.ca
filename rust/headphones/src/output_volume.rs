// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The volume of each hardware output: the one place that sets it.
//!
//! Why a separate file: the level, DIM and MUTE of an output's M475A are the output's own volume (sinks.rs), and
//! a volume set in one jump of 20 decibels can click (XTM (Ward-Beck XTM console) issue 437). Here one thread for each
//! output moves its volume: a DIM or a DIM DEPTH change goes in steps of at most STEP_DECIBELS, the newest wish wins
//! between two steps, and MUTE acts first. lib.rs calls `set` (`apply_volume`: a POST, an output seen for the first time, a change of loudspeakers); nothing else calls pactl for a volume.
//!
//! `Mover` is the rule with no sound server, so the tests check it alone.

use super::{knob_decibels, OutputSettings, Settings};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use wbs_common::pactl::run_command;

/// The largest move of one step of a glide, in decibels. Why: a step of 2 decibels on a volume is not heard as a click.
pub const STEP_DECIBELS: f64 = 2.0;
/// The pause between two steps of a glide. Why: each step is one pactl call; the sound server needs time to act on it.
const STEP_PAUSE: Duration = Duration::from_millis(5);

/// What an output's volume must be: the volume in decibels (None: off, the bottom of the wheel), the mute, and
/// whether the move may glide. A part that the operator does not hold is left as the computer has it.
///
/// Why: the callers say what they want; the output's thread decides the steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    /// The volume, in decibels under full (0 = full). None: off.
    pub decibels: Option<f64>,
    /// The operator holds the volume (set the level or DIM). False: the volume is not touched.
    pub sets_volume: bool,
    /// MUTE. None: the operator does not hold it, and the mute is not touched.
    pub mute: Option<bool>,
    /// The move goes in steps (a DIM or a DIM DEPTH change). False: at once (the wheel, as before).
    pub glide: bool,
    /// The volume that the computer has, in decibels, where it is known. Why: the first DIM of an output that this
    /// thread never set glides from there.
    pub start: Option<f64>,
}

impl Wish {
    /// Gives a wish that holds both the volume and the mute. Why: the usual case of an output that the operator set.
    pub fn held(decibels: Option<f64>, mute: bool, glide: bool) -> Self {
        Wish { decibels, sets_volume: true, mute: Some(mute), glide, start: None }
    }
}

/// Gives the wish of an output's M475A: the volume only when the operator set the level or DIM, the mute only when
/// the operator muted or unmuted (a saved mute is always kept: it is the safe way). `start`: the computer's volume.
///
/// Why: a new module must never make sound louder or unmute anything by itself.
pub fn wish_of(output: &OutputSettings, glide: bool, start: Option<f64>) -> Wish {
    Wish {
        decibels: volume_decibels(&output.settings),
        sets_volume: output.holds_level,
        mute: (output.holds_mute || output.settings.mute).then_some(output.settings.mute),
        glide,
        start,
    }
}

/// Gives the volume that the settings of an M475A ask of its output, in decibels: the wheel, and DIM by its own depth.
/// None: off (the bottom of the wheel).
///
/// Why: the wish and `sink_volume_argument` use the same sum.
pub fn volume_decibels(settings: &Settings) -> Option<f64> {
    knob_decibels(settings.level).map(|knob| knob + if settings.dim { settings.dim_decibels } else { 0.0 })
}

/// Gives the raw pactl volume of `decibels` (None: off). The value is absolute, because "-20dB" is a step down in
/// pactl. 65536 = 0 decibels, on the cubic scale: decibels = 60·log10(volume/65536).
///
/// Why: pactl takes this number.
pub fn volume_argument(decibels: Option<f64>) -> String {
    match decibels {
        None => "0".into(),
        Some(value) => format!("{}", (65536.0 * 10f64.powf(value / 60.0)).round() as u32),
    }
}

/// Gives the volumes of a glide from `from` to `to`, in decibels: each at most STEP_DECIBELS from the one before, and
/// the last is exactly `to`. The same volume gives no step.
///
/// Why: the glide must end on the target, not near it.
pub fn volume_steps(from: f64, to: f64) -> Vec<f64> {
    let distance = to - from;
    let count = (distance.abs() / STEP_DECIBELS).ceil() as usize;
    (1..=count).map(|number| if number == count { to } else { from + distance * number as f64 / count as f64 }).collect()
}

/// One call to the sound server.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Set the mute of the output.
    Mute(bool),
    /// Set the volume of the output, in decibels (None: off).
    Volume(Option<f64>),
}

/// What the output's thread knows of its output: the volume and the mute that it last set. None: not known yet.
///
/// Why: the first setting after a start goes at once, because the present volume is not known.
#[derive(Debug, Default)]
pub struct Mover {
    volume: Option<Option<f64>>,
    mute: Option<bool>,
}

impl Mover {
    /// Gives the next call toward `wish`, and counts it as done. None: the output is as wished.
    ///
    /// The order: MUTE on comes first and at once; then the volume (in one step while muted, while not known, to or
    /// from off, or when the wish does not glide; else one step of at most STEP_DECIBELS); MUTE off comes last, when
    /// the volume is there.
    ///
    /// Why: the thread asks again after each call, with the newest wish, so a new wish replaces the old between two steps.
    pub fn step(&mut self, wish: &Wish) -> Option<Command> {
        if wish.mute == Some(true) && self.mute != Some(true) {
            self.mute = Some(true);
            return Some(Command::Mute(true));
        }
        if wish.sets_volume && self.volume != Some(wish.decibels) {
            let present = self.volume.or(wish.start.map(Some));
            let next = match (present, wish.decibels) {
                (Some(Some(from)), Some(to)) if wish.glide && wish.mute != Some(true) => volume_steps(from, to).first().copied().or(Some(to)),
                (_, target) => target,
            };
            self.volume = Some(next);
            return Some(Command::Volume(next));
        }
        match wish.mute {
            Some(mute) if self.mute != Some(mute) => {
                self.mute = Some(mute);
                Some(Command::Mute(mute))
            }
            _ => None,
        }
    }
}

/// The newest wish of one output, and the bell that wakes its thread.
#[derive(Default)]
struct Slot {
    wish: Mutex<Option<Wish>>,
    bell: Condvar,
}

/// The slot of each output that has a thread, by sink name.
static SLOTS: OnceLock<Mutex<HashMap<String, Arc<Slot>>>> = OnceLock::new();

/// Asks for the volume of a hardware output. It returns at once: the output's thread (started at the first call)
/// makes the calls. A dry run does nothing.
///
/// Why: this is the only door to an output's volume, so two changes never cross.
pub fn set(sink: &str, wish: Wish) {
    if wbs_common::dry_run() {
        return;
    }
    let slot = {
        let mut slots = SLOTS.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match slots.get(sink) {
            Some(slot) => slot.clone(),
            None => {
                let slot: Arc<Slot> = Arc::default();
                let (thread_slot, thread_sink) = (slot.clone(), sink.to_string());
                if thread::Builder::new().name("output-volume".into()).spawn(move || run(&thread_sink, &thread_slot)).is_err() {
                    wbs_log::warn("headphones", &format!("{sink}: no thread for its volume"));
                    return;
                }
                slots.insert(sink.to_string(), slot.clone());
                slot
            }
        }
    };
    *slot.wish.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(wish);
    slot.bell.notify_one();
}

/// The thread of one output: it waits for a wish, then makes one call after another until the output is as the
/// newest wish says.
fn run(sink: &str, slot: &Slot) {
    let mut mover = Mover::default();
    let mut wish: Option<Wish> = None;
    loop {
        {
            let mut newest = slot.wish.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            // Nothing to do and nothing new: sleep until the bell.
            while newest.is_none() && wish.as_ref().is_none_or(|present| mover.peek(present)) {
                newest = slot.bell.wait(newest).unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            if let Some(fresh) = newest.take() {
                wish = Some(fresh);
            }
        }
        let Some(present) = wish.as_ref() else { continue };
        match mover.step(present) {
            Some(Command::Mute(mute)) => call(sink, &["pactl", "set-sink-mute", sink, if mute { "1" } else { "0" }]),
            Some(Command::Volume(decibels)) => {
                call(sink, &["pactl", "set-sink-volume", sink, &volume_argument(decibels)]);
                thread::sleep(STEP_PAUSE);
            }
            None => {}
        }
    }
}

impl Mover {
    /// Tells if the output is already as `wish` says (no call left). Why: the thread sleeps then.
    fn peek(&self, wish: &Wish) -> bool {
        (!wish.sets_volume || self.volume == Some(wish.decibels)) && wish.mute.is_none_or(|mute| self.mute == Some(mute))
    }
}

/// Runs one pactl call and logs a warning when it fails. Why: a failed volume must be seen in the log.
fn call(sink: &str, command_line: &[&str]) {
    let (status, _, error) = run_command(command_line);
    if status != 0 {
        wbs_log::warn("headphones", &format!("{sink}: {}: {error}", command_line[1..].join(" ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the mover until the output is as wished, and gives the calls.
    fn calls(mover: &mut Mover, wish: &Wish) -> Vec<Command> {
        std::iter::from_fn(|| mover.step(wish)).collect()
    }

    #[test]
    fn steps_are_small_and_end_exactly_on_the_target() {
        for (from, to) in [(-30.0, -50.0), (-50.0, -30.0), (0.0, -15.0), (-12.5, -42.5), (-30.0, -31.0), (-7.3, -37.3)] {
            let steps = volume_steps(from, to);
            assert_eq!(steps.last(), Some(&to), "{from} to {to} ends exactly on the target");
            let mut before = from;
            for step in &steps {
                assert!((step - before).abs() <= STEP_DECIBELS + 1e-9, "{from} to {to}: a step of {}", step - before);
                before = *step;
            }
        }
        assert!(volume_steps(-20.0, -20.0).is_empty(), "the same volume: no step");
    }

    #[test]
    fn the_first_setting_goes_at_once() {
        let mut mover = Mover::default();
        let wish = Wish::held(Some(-50.0), false, true);
        assert_eq!(calls(&mut mover, &wish), [Command::Volume(Some(-50.0)), Command::Mute(false)], "the present volume is not known");
        assert_eq!(mover.step(&wish), None);
    }

    #[test]
    fn dim_glides_and_the_wheel_goes_at_once() {
        let mut mover = Mover::default();
        calls(&mut mover, &Wish::held(Some(-30.0), false, false));
        let dimmed = calls(&mut mover, &Wish::held(Some(-50.0), false, true));
        assert_eq!(dimmed.len(), 10, "20 decibels in steps of 2");
        assert_eq!(dimmed.last(), Some(&Command::Volume(Some(-50.0))));
        assert_eq!(calls(&mut mover, &Wish::held(Some(-10.0), false, false)), [Command::Volume(Some(-10.0))], "the wheel: one call");
        assert_eq!(calls(&mut mover, &Wish::held(None, false, true)), [Command::Volume(None)], "to off: one call");
        assert_eq!(calls(&mut mover, &Wish::held(Some(-10.0), false, true)), [Command::Volume(Some(-10.0))], "from off: one call");
    }

    #[test]
    fn a_new_wish_replaces_the_old_between_two_steps() {
        let mut mover = Mover::default();
        calls(&mut mover, &Wish::held(Some(-30.0), false, false));
        let down = Wish::held(Some(-50.0), false, true);
        assert_eq!(mover.step(&down), Some(Command::Volume(Some(-32.0))));
        assert_eq!(mover.step(&down), Some(Command::Volume(Some(-34.0))));
        // DIM off again before the glide ended: it turns round from where it is.
        let back = Wish::held(Some(-30.0), false, true);
        assert_eq!(calls(&mut mover, &back), [Command::Volume(Some(-32.0)), Command::Volume(Some(-30.0))]);
    }

    #[test]
    fn mute_comes_before_the_volume_and_unmute_after_it() {
        let mut mover = Mover::default();
        calls(&mut mover, &Wish::held(Some(-30.0), false, false));
        let muted = calls(&mut mover, &Wish::held(Some(-50.0), true, true));
        assert_eq!(muted, [Command::Mute(true), Command::Volume(Some(-50.0))], "mute first; while muted the volume goes in one step");
        let open = calls(&mut mover, &Wish::held(Some(-30.0), false, false));
        assert_eq!(open, [Command::Volume(Some(-30.0)), Command::Mute(false)], "the volume is there before the output opens");
    }

    #[test]
    fn what_the_operator_does_not_hold_is_not_touched() {
        let mut mover = Mover::default();
        let passive = Wish { decibels: Some(-30.0), sets_volume: false, mute: None, glide: false, start: None };
        assert_eq!(calls(&mut mover, &passive), [], "a module that nobody set: no call");
        let muted_only = Wish { mute: Some(true), ..passive.clone() };
        assert_eq!(calls(&mut mover, &muted_only), [Command::Mute(true)], "the mute alone: the volume stays");
        // The first DIM of an output at the computer's volume (−10 decibels): it glides from there.
        let mut fresh = Mover::default();
        let dimmed = calls(&mut fresh, &Wish { decibels: Some(-30.0), sets_volume: true, mute: None, glide: true, start: Some(-10.0) });
        assert_eq!((dimmed.len(), dimmed.first(), dimmed.last()), (10, Some(&Command::Volume(Some(-12.0))), Some(&Command::Volume(Some(-30.0)))), "no unmute at the end");
    }

    #[test]
    fn the_volume_argument_is_the_cubic_scale() {
        assert_eq!(volume_argument(Some(0.0)), "65536");
        assert_eq!(volume_argument(Some(-30.0)), "20724");
        assert_eq!(volume_argument(None), "0");
    }
}
