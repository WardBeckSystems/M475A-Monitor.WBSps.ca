// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The control room: two pairs of loudspeakers, A and B, on two hardware outputs, with a trim each (XTM (Ward-Beck XTM
//! console) issue 436).
//!
//! Why a separate file: which loudspeaker plays, what B takes from A and what each output's volume must be are rules
//! with no sound server, so the tests check them alone. lib.rs holds the state and the API (Application Programming
//! Interface); watch.rs asks `feed_open` for each block; output_volume.rs sets the volumes.
//!
//! The rules:
//! - Loudspeaker A is the M475A of its output. B follows A in everything (`effective`) but its trim and its CEILING.
//! - Only one pair is open. The other output is muted, and its feed is at zero.
//! - A trim goes from TRIM_MINIMUM to 0 decibels: turn the louder pair down. A trim never adds gain, because the
//!   limiter comes before the output volume.
//! - When the playing pair is unplugged, the other plays, with its own trim.
//!
//! The name is `control_room` in the API, in headphones.json and in the parameters: `room` is the word of the rooms
//! and their mutes (XTM issue 402).

use super::output_volume::{volume_decibels, wish_of, Wish};
use super::{OutputSettings, Settings};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The lowest trim of a pair of loudspeakers, in decibels.
pub const TRIM_MINIMUM: f64 = -20.0;
/// The highest trim, in decibels. Why: a trim never adds gain.
pub const TRIM_MAXIMUM: f64 = 0.0;
/// The names of the two pairs in the API.
pub const PLACES: [&str; 2] = ["a", "b"];

/// The control room, as headphones.json keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlRoom {
    /// The hardware output (sink name) of loudspeakers A and B. "": not picked.
    pub loudspeakers: [String; 2],
    /// The trim of A and of B, in decibels (`TRIM_MINIMUM` … `TRIM_MAXIMUM`).
    pub trims: [f64; 2],
    /// The pair that the operator chose: 0 = A, 1 = B.
    pub playing: usize,
    /// False for the moment of a change of loudspeakers: both feeds are at zero while the outputs are switched.
    /// Never saved.
    pub open: bool,
}

/// No loudspeakers picked, no trim, A chosen. Why: an old headphones.json has no control room.
impl Default for ControlRoom {
    fn default() -> Self {
        ControlRoom { loudspeakers: [String::new(), String::new()], trims: [0.0, 0.0], playing: 0, open: true }
    }
}

impl ControlRoom {
    /// Tells if loudspeaker A is picked. Why: without A there is no control room, and each M475A is on its own.
    pub fn is_set(&self) -> bool {
        !self.loudspeakers[0].is_empty()
    }
    /// Gives the place of `sink` in the room: 0 = A, 1 = B, None = not a loudspeaker of the room.
    pub fn place_of(&self, sink: &str) -> Option<usize> {
        if !self.is_set() || sink.is_empty() {
            return None;
        }
        self.loudspeakers.iter().position(|loudspeaker| loudspeaker == sink)
    }
    /// Gives the pair that plays now: the chosen one while its output is there, else the other while that is there.
    /// None: neither output is there.
    ///
    /// Why: when the playing pair is unplugged, the other plays (never silence while a pair is left).
    pub fn playing_now(&self, present: &[String]) -> Option<usize> {
        let there = |place: usize| !self.loudspeakers[place].is_empty() && present.contains(&self.loudspeakers[place]);
        let chosen = self.playing.min(1);
        [chosen, 1 - chosen].into_iter().find(|place| there(*place))
    }
    /// Tells if the feed of `sink` may sound: it is not in the room, or it is the pair that plays now and the room
    /// is not in the middle of a change.
    ///
    /// Why: the feed of the other pair runs at zero, so a change of loudspeakers needs no restart (3 seconds of fade).
    pub fn feed_open(&self, sink: &str, present: &[String]) -> bool {
        match self.place_of(sink) {
            None => true,
            Some(place) => self.open && self.playing_now(present) == Some(place),
        }
    }
}

/// Gives the settings that count for the M475A of `sink`: its own, or, for loudspeaker B of the control room, those of
/// A with B's own CEILING. None: no M475A is kept for it.
///
/// Why: B follows A in everything but trim and CEILING, and one function says so for the feeds, the volume and the status.
pub fn effective(room: &ControlRoom, outputs: &BTreeMap<String, OutputSettings>, sink: &str) -> Option<Settings> {
    let own = outputs.get(sink).map(|output| output.settings.clone());
    if room.place_of(sink) != Some(1) {
        return own;
    }
    let leader = outputs.get(&room.loudspeakers[0])?.settings.clone();
    Some(Settings { ceiling_decibels: own.map(|settings| settings.ceiling_decibels).unwrap_or(leader.ceiling_decibels), ..leader })
}

/// Gives what the volume of the output `sink` must be: the wheel and DIM of its effective settings, plus its trim in
/// the room; muted by MUTE, and muted while the other pair plays. The room holds the volume and the mute of its pairs.
/// None: no M475A is kept for it.
///
/// Why: output_volume.rs sets it; never two pairs open, and never above full volume.
pub fn wish(room: &ControlRoom, outputs: &BTreeMap<String, OutputSettings>, present: &[String], sink: &str, glide: bool) -> Option<Wish> {
    // An output outside the room: only what the operator holds on its own M475A (output_volume::wish_of).
    let Some(place) = room.place_of(sink) else { return outputs.get(sink).map(|output| wish_of(output, glide, None)) };
    let settings = effective(room, outputs, sink)?;
    let trim = room.trims[place].clamp(TRIM_MINIMUM, TRIM_MAXIMUM);
    let other_plays = room.playing_now(present) != Some(place);
    Some(Wish::held(volume_decibels(&settings).map(|decibels| (decibels + trim).min(0.0)), settings.mute || other_plays, glide))
}

/// Gives the control room for GET /api/headphones: the two outputs, which plays, which are there, the trims, and the
/// controls of loudspeaker A (the controls of the room).
pub fn status(room: &ControlRoom, outputs: &BTreeMap<String, OutputSettings>, present: &[String]) -> Value {
    let settings = outputs.get(&room.loudspeakers[0]).filter(|_| room.is_set()).map(|output| output.settings.clone()).unwrap_or(Settings { source: String::new(), ..Settings::default() });
    let there = |place: usize| !room.loudspeakers[place].is_empty() && present.contains(&room.loudspeakers[place]);
    json!({
        "set": room.is_set(), "a": room.loudspeakers[0], "b": room.loudspeakers[1],
        "playing": PLACES[room.playing.min(1)], "playing_now": room.playing_now(present).map(|place| PLACES[place]),
        "there": {"a": there(0), "b": there(1)}, "trim_a_db": room.trims[0], "trim_b_db": room.trims[1],
        "trim_range": [TRIM_MINIMUM, TRIM_MAXIMUM],
        "level": settings.level, "source": settings.source, "preselect": settings.preselect, "hear": super::preselect::hear_word(settings.preselect),
        "mute": settings.mute, "dim": settings.dim, "dim_db": settings.dim_decibels, "mono": settings.mono,
        "cut_left": settings.cut_left, "cut_right": settings.cut_right, "invert_right": settings.invert_right, "checks": super::any_check(&settings),
    })
}

/// The keys of a control room POST that belong to the room itself; each other key is a control of loudspeaker A.
pub const ROOM_KEYS: [&str; 5] = ["a", "b", "trim_a_db", "trim_b_db", "playing"];

/// Applies the room's own keys of a POST body to a copy of the room: "a" and "b" (an output of `known`, or "" for
/// none), "trim_a_db" and "trim_b_db", "playing" ("a" or "b"). A bad value changes nothing and gives an error.
///
/// Why: the API and the tests use the same checks.
pub fn apply(room: &ControlRoom, data: &serde_json::Map<String, Value>, known: &[String]) -> Result<ControlRoom, String> {
    let mut updated = room.clone();
    for (place, key) in PLACES.iter().enumerate() {
        if let Some(value) = data.get(*key) {
            let sink = value.as_str().filter(|name| name.is_empty() || known.iter().any(|output| output == name)).ok_or(format!("{key} must be a hardware output of the Tap, or \"\""))?;
            updated.loudspeakers[place] = sink.to_string();
        }
        if let Some(value) = data.get(&format!("trim_{key}_db")) {
            updated.trims[place] = value.as_f64().filter(|trim| (TRIM_MINIMUM..=TRIM_MAXIMUM).contains(trim)).ok_or(format!("trim_{key}_db must be -20 to 0"))?;
        }
    }
    if !updated.loudspeakers[1].is_empty() && updated.loudspeakers[0] == updated.loudspeakers[1] {
        return Err("loudspeakers A and B must be two outputs".into());
    }
    if updated.loudspeakers[0].is_empty() && !updated.loudspeakers[1].is_empty() {
        return Err("pick loudspeaker A first".into());
    }
    if let Some(value) = data.get("playing") {
        updated.playing = value.as_str().and_then(|word| PLACES.iter().position(|place| *place == word)).ok_or("playing must be a or b")?;
    }
    if updated.loudspeakers[updated.playing.min(1)].is_empty() {
        if data.contains_key("playing") {
            return Err(format!("loudspeaker {} is not picked", PLACES[updated.playing.min(1)].to_uppercase()));
        }
        // The chosen pair was taken out of the room: A is chosen again.
        updated.playing = 0;
    }
    Ok(updated)
}

/// Reads the control room from the saved file. A missing or bad value gives the default. A saved trim is clamped.
///
/// Why: an old headphones.json loads with no room.
pub fn parse_saved(saved: Option<&Value>) -> ControlRoom {
    let Some(room) = saved.and_then(|object| object.get("control_room")) else { return ControlRoom::default() };
    let text = |key: &str| room.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let trim = |key: &str| room.get(key).and_then(Value::as_f64).unwrap_or(0.0).clamp(TRIM_MINIMUM, TRIM_MAXIMUM);
    let mut parsed = ControlRoom { loudspeakers: [text("a"), text("b")], trims: [trim("trim_a_db"), trim("trim_b_db")], playing: usize::from(room.get("playing").and_then(Value::as_str) == Some("b")), open: true };
    if parsed.loudspeakers[0].is_empty() || parsed.loudspeakers[0] == parsed.loudspeakers[1] {
        parsed.loudspeakers[1].clear();
    }
    if parsed.loudspeakers[parsed.playing].is_empty() {
        parsed.playing = 0;
    }
    parsed
}

/// Gives the JSON (JavaScript Object Notation) of the control room for headphones.json.
pub fn saved_json(room: &ControlRoom) -> Value {
    json!({"a": room.loudspeakers[0], "b": room.loudspeakers[1], "trim_a_db": room.trims[0], "trim_b_db": room.trims[1], "playing": PLACES[room.playing.min(1)]})
}

#[cfg(test)]
mod tests {
    use super::*;

    const USB: &str = "alsa_output.usb";
    const HDMI: &str = "alsa_output.hdmi";

    /// A room with A on the USB (Universal Serial Bus) card and B on HDMI (High-Definition Multimedia Interface), B trimmed 4.5 decibels down, and the two M475As.
    fn room_and_outputs() -> (ControlRoom, BTreeMap<String, OutputSettings>) {
        let room = ControlRoom { loudspeakers: [USB.into(), HDMI.into()], trims: [0.0, -4.5], ..ControlRoom::default() };
        let mut outputs = BTreeMap::new();
        outputs.insert(USB.to_string(), OutputSettings { settings: Settings { level: 1.0, source: "wbs_hw1".into(), ..Settings::default() }, ..OutputSettings::default() });
        outputs.insert(HDMI.to_string(), OutputSettings { settings: Settings { level: 0.2, ceiling_decibels: -6.0, mute: true, source: String::new(), ..Settings::default() }, ..OutputSettings::default() });
        (room, outputs)
    }

    fn both() -> Vec<String> {
        vec![USB.to_string(), HDMI.to_string()]
    }

    #[test]
    fn the_second_pair_follows_the_first_but_keeps_its_ceiling() {
        let (room, outputs) = room_and_outputs();
        let follower = effective(&room, &outputs, HDMI).unwrap();
        assert_eq!((follower.level, follower.source.as_str(), follower.mute, follower.ceiling_decibels), (1.0, "wbs_hw1", false, -6.0));
        assert_eq!(effective(&room, &outputs, USB).unwrap(), outputs[USB].settings, "A is its own M475A");
        assert_eq!(effective(&ControlRoom::default(), &outputs, HDMI).unwrap(), outputs[HDMI].settings, "no room: each M475A on its own");
    }

    #[test]
    fn never_two_pairs_open_and_never_above_full_volume() {
        let (mut room, mut outputs) = room_and_outputs();
        for playing in [0, 1] {
            for present in [both(), vec![USB.to_string()], vec![HDMI.to_string()]] {
                room.playing = playing;
                let wishes: Vec<Wish> = present.iter().map(|sink| wish(&room, &outputs, &present, sink, false).unwrap()).collect();
                assert_eq!(wishes.iter().filter(|wish| wish.mute == Some(false)).count(), 1, "exactly one pair is open (chosen {playing}, there {present:?})");
                assert_eq!(present.iter().filter(|sink| room.feed_open(sink, &present)).count(), 1, "exactly one feed sounds");
                assert!(wishes.iter().all(|wish| wish.decibels.is_none_or(|decibels| decibels <= 0.0)), "never above full volume");
            }
        }
        // The trim is added to the wheel: A at full is 0, B at full is its trim.
        room.playing = 1;
        assert_eq!(wish(&room, &outputs, &both(), HDMI, false).unwrap().decibels, Some(-4.5));
        assert_eq!(wish(&room, &outputs, &both(), USB, false).unwrap(), Wish::held(Some(0.0), true, false));
        // MUTE of the room mutes the pair that plays too.
        outputs.get_mut(USB).unwrap().settings.mute = true;
        assert_eq!(wish(&room, &outputs, &both(), HDMI, false).unwrap().mute, Some(true));
        // During a change of loudspeakers no feed sounds.
        room.open = false;
        assert!(!room.feed_open(USB, &both()) && !room.feed_open(HDMI, &both()));
        assert!(room.feed_open("alsa_output.other", &both()), "an output outside the room is not touched");
    }

    #[test]
    fn an_unplugged_pair_gives_way_to_the_other_with_its_trim() {
        let (room, outputs) = room_and_outputs();
        assert_eq!(room.playing_now(&both()), Some(0));
        let only_second = vec![HDMI.to_string()];
        assert_eq!(room.playing_now(&only_second), Some(1), "A is unplugged: B plays");
        assert_eq!(wish(&room, &outputs, &only_second, HDMI, false).unwrap(), Wish::held(Some(-4.5), false, false));
        assert_eq!(room.playing_now(&[]), None);
        assert_eq!(room.playing_now(&both()), Some(0), "A is back: A plays again, as chosen");
    }

    #[test]
    fn bad_values_change_nothing() {
        let (room, _) = room_and_outputs();
        let known = both();
        let body = |text: &str| serde_json::from_str::<Value>(text).unwrap().as_object().unwrap().clone();
        for refused in [r#"{"a":"nowhere"}"#, r#"{"b":"alsa_output.usb"}"#, r#"{"trim_b_db":3}"#, r#"{"trim_a_db":-21}"#, r#"{"playing":"c"}"#, r#"{"a":"","b":"alsa_output.hdmi"}"#] {
            assert!(apply(&room, &body(refused), &known).is_err(), "{refused}");
        }
        assert!(apply(&ControlRoom::default(), &body(r#"{"playing":"b"}"#), &known).is_err(), "B is not picked");
        let changed = apply(&room, &body(r#"{"playing":"b","trim_b_db":-6}"#), &known).unwrap();
        assert_eq!((changed.playing, changed.trims[1]), (1, -6.0));
        let without = apply(&changed, &body(r#"{"b":""}"#), &known).unwrap();
        assert_eq!(without.playing, 0, "B was taken out while it was chosen: A is chosen");
        let cleared = apply(&room, &body(r#"{"a":"","b":""}"#), &known).unwrap();
        assert!(!cleared.is_set());
    }

    #[test]
    fn an_old_file_has_no_room_and_a_saved_room_comes_back() {
        assert_eq!(parse_saved(None), ControlRoom::default());
        assert_eq!(parse_saved(Some(&json!({"level": 0.3}))), ControlRoom::default(), "a file from before the control room");
        let (mut room, _) = room_and_outputs();
        room.playing = 1;
        assert_eq!(parse_saved(Some(&json!({"control_room": saved_json(&room)}))), room, "a restart: the same loudspeaker");
        let clamped = parse_saved(Some(&json!({"control_room": {"a": USB, "b": USB, "trim_a_db": 9, "playing": "b"}})));
        assert_eq!((clamped.loudspeakers[1].as_str(), clamped.trims[0], clamped.playing), ("", 0.0, 0));
    }
}
