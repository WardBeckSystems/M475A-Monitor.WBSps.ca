// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The tests of lib.rs: the settings, the plan of the feeds, the devices, the control room and the passive outputs.

use super::*;
#[allow(unused_imports)]
use super::room_set::*;

#[test]
fn only_output_events_wake_the_watcher() {
    assert!(about_outputs("Event 'new' on sink #57"));
    assert!(about_outputs("Event 'change' on card #3"));
    assert!(about_outputs("Event 'change' on server #-1"));
    assert!(!about_outputs("Event 'new' on sink-input #812"), "a feed's own stream");
    assert!(!about_outputs("Event 'change' on source-output #4"));
    assert!(!about_outputs("Event 'change' on source #9"));
}

#[test]
fn devices_cue_hp_then_each_output() {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    assert_eq!(devices_of(&state).iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["cue-hp", "control-room"]);
    state.present.push(HardwareOutput { sink: "alsa_output.usb".into(), label: "USB Audio".into(), card: "1".into(), card_name: "USB".into(), ..Default::default() });
    let listed = devices_of(&state);
    assert_eq!(listed.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["cue-hp", "m475a:alsa_output.usb", "control-room"]);
    assert!(listed.iter().all(|device| device.kind == "monitor"));
    assert_eq!(listed[0].reads, ["wbs_hw2"]);
}

#[test]
fn sink_volume_follows_the_wheel() {
    let mut settings = Settings { level: 1.0, ..Settings::default() };
    assert_eq!(sink_volume_argument(&settings), "65536");
    settings.level = 0.5; // -30 decibels
    assert_eq!(sink_volume_argument(&settings), "20724");
    settings.dim = true; // -50 decibels
    assert_eq!(sink_volume_argument(&settings), "9619");
    settings.dim_decibels = -10.0; // -40 decibels: its own depth
    assert_eq!(sink_volume_argument(&settings), "14119");
    settings.level = 0.0;
    assert_eq!(sink_volume_argument(&settings), "0");
}

#[test]
fn finds_bluetooth_and_plugged_jacks_only() {
    let sinks: Vec<Value> = serde_json::from_str(r#"[
        {"name":"bluez_output.AA_BB.1","description":"WH-1000XM4","active_port":""},
        {"name":"alsa_output.pci-0000_00_1f.3.analog-stereo","description":"Built-in","active_port":"analog-output-headphones"},
        {"name":"alsa_output.pci-0000_01_00.1.hdmi","description":"HDMI","active_port":"hdmi-output-0"},
        {"name":"alsa_output.usb.analog-stereo","description":"USB","active_port":"analog-output-speaker"},
        {"name":"wbs_hw2","description":"TAP HW 2","active_port":""}]"#).unwrap();
    let phones = find(&sinks);
    assert_eq!(phones.iter().map(|found| found.kind).collect::<Vec<_>>(), ["bluetooth", "wired"]);
}

#[test]
fn starts_safe_and_fades_up() {
    assert_eq!(ramp_decibels(0.0, -6.0), SAFE_DECIBELS);
    assert!((ramp_decibels(RAMP_SECONDS / 2.0, -6.0) - (SAFE_DECIBELS - 6.0) / 2.0).abs() < 1e-9);
    assert_eq!(ramp_decibels(RAMP_SECONDS, -6.0), -6.0);
    assert_eq!(knob_decibels(0.0), None, "the bottom of the knob is off");
    assert_eq!(knob_decibels(1.0), Some(0.0));
}

#[test]
fn never_past_the_ceiling() {
    let ceiling = 10f32.powf(-12.0 / 20.0);
    let mut limiter = Limiter::new();
    for sample_index in 0..48000 {
        let sample = if sample_index % 2 == 0 { 1.0 } else { -1.0 };
        let (mut left, mut right) = (sample, sample * 0.5);
        limiter.frame(&mut left, &mut right, ceiling);
        assert!(left.abs() <= ceiling + 1e-6 && right.abs() <= ceiling + 1e-6);
    }
    let (mut left, mut right) = (0.01f32, 0.01f32);
    let mut quiet = Limiter::new();
    quiet.frame(&mut left, &mut right, ceiling);
    assert_eq!(left, 0.01, "quiet audio passes untouched");
}

fn object_from(text: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(text).unwrap().as_object().unwrap().clone()
}

#[test]
fn every_other_output_gets_its_own_monitor_module() {
    let sinks: Vec<Value> = serde_json::from_str(r#"[
        {"name":"bluez_output.AA_BB.1","description":"WH-1000XM4","active_port":""},
        {"name":"alsa_output.pci-0000_01_00.1.hdmi","description":"HDMI","active_port":"hdmi-output-0",
         "mute":false,"volume":{"front-left":{"value":32768}},
         "properties":{"device.api":"alsa","alsa.driver_name":"snd_hda_intel","alsa.card":"0","alsa.card_name":"HDA NVidia"}},
        {"name":"easyeffects_sink","description":"Easy Effects","properties":{"factory.name":"support.null-audio-sink"}},
        {"name":"alsa_output.platform-snd_aloop.0.analog-stereo","description":"Loopback","active_port":"",
         "properties":{"device.api":"alsa","alsa.driver_name":"snd_aloop","alsa.card":"4","alsa.card_name":"Loopback"}},
        {"name":"wbs_hw1","description":"TAP HW 1","active_port":""},
        {"name":"XTM_Audio_Sink","description":"XTM","active_port":""}]"#).unwrap();
    let outputs = outputs_of(&sinks, &find(&sinks));
    assert_eq!(outputs.iter().map(|output| output.sink.as_str()).collect::<Vec<_>>(),
        ["alsa_output.pci-0000_01_00.1.hdmi"], "no loopback, virtual, Tap or headphone sink");
    let level = outputs[0].system_level.expect("the computer's volume");
    assert!((level - (1.0 + 3.0 * 0.5f64.log10() / 3.0)).abs() < 1e-9 && !outputs[0].system_mute, "{level}");
    assert_eq!((outputs[0].card.as_str(), outputs[0].card_name.as_str()), ("0", "HDA NVidia"));
}

#[test]
fn an_output_monitor_module_starts_off_and_may_be_switched_off() {
    let mut settings = OutputSettings::default().settings;
    assert_eq!(settings.source, "", "plays nothing until a key is pressed");
    apply(&mut settings, &object_from(r#"{"source":"wbs_hw1","level":0.8,"mute":true}"#), true).unwrap();
    assert_eq!((settings.source.as_str(), settings.level, settings.mute), ("wbs_hw1", 0.8, true));
    apply(&mut settings, &object_from(r#"{"source":null}"#), true).unwrap();
    assert_eq!(settings.source, "");
    apply(&mut settings, &object_from(r#"{"source":""}"#), true).unwrap();
    assert_eq!(settings.source, "");
}

/// SOLO IN: until it is pressed, Cue/HP follows the console and an output follows it on a mix; the key overrides that,
/// and only a pressed key is saved.
#[test]
fn solo_in_keeps_the_old_behaviour_until_it_is_pressed() {
    let mut settings = OutputSettings::default().settings;
    assert!(follows_the_console(true, &settings) && !follows_the_console(false, &settings), "an output that is off");
    for (source, follows) in [("wbs_hw1", true), ("wbs_hw2", true), ("wbs_meter_tap", false), ("wbs_test_point", false)] {
        settings.source = source.into();
        assert_eq!(follows_the_console(false, &settings), follows, "{source}");
    }
    apply(&mut settings, &object_from(r#"{"solo_in":true}"#), true).unwrap();
    assert!(follows_the_console(false, &settings));
    apply(&mut settings, &object_from(r#"{"solo_in":false}"#), true).unwrap();
    assert!(!follows_the_console(true, &settings));
    assert!(apply(&mut settings, &object_from(r#"{"solo_in":1}"#), true).is_err());
    let (kept, _) = parse_saved(Some(&json!({"solo_in": false})));
    assert_eq!((kept.solo_in, parse_saved(Some(&json!({}))).0.solo_in), (Some(false), None));
}

#[test]
fn cue_hp_always_has_an_input_and_bad_values_change_nothing() {
    let mut settings = Settings::default();
    assert!(apply(&mut settings, &object_from(r#"{"source":""}"#), false).is_err());
    assert!(apply(&mut settings, &object_from(r#"{"level":0.9,"source":"nowhere"}"#), true).is_err());
    assert_eq!(settings, Settings::default(), "a refused body leaves the settings alone");
    apply(&mut settings, &object_from(r#"{"ceiling_db":-60,"level":3}"#), false).unwrap();
    assert_eq!((settings.ceiling_decibels, settings.level), (CEILING_MINIMUM, 1.0));
    // The DIM DEPTH is not clamped: a 20 (for −20) would silently become −10.
    for refused in [r#"{"dim_db":20}"#, r#"{"dim_db":-31}"#, r#"{"dim_db":-9.5}"#, r#"{"dim_db":"deep"}"#, r#"{"dim":true,"dim_db":0}"#] {
        assert!(apply(&mut settings, &object_from(refused), false).is_err(), "{refused}");
    }
    assert_eq!((settings.dim, settings.dim_decibels), (false, DIM_DECIBELS), "a refused depth changes nothing");
    apply(&mut settings, &object_from(r#"{"dim_db":-12.5}"#), false).unwrap();
    assert_eq!(settings.dim_decibels, -12.5, "any number in the range");
}

#[test]
fn saved_settings_keep_the_old_keys_and_add_outputs() {
    let saved: Value = serde_json::from_str(r#"{"level":0.3,"ceiling_db":-18,"follow":true,"source":"wbs_hw1","mute":false,"mono":true,
        "outputs":{"alsa_output.hdmi":{"level":0.6,"ceiling_db":-6,"source":"wbs_hw1","mute":true,"mono":false,"replaced":"wbs_hw1"},
                   "alsa_output.usb":{"source":"bogus"}}}"#).unwrap();
    let (cue_settings, outputs) = parse_saved(Some(&saved));
    assert_eq!((cue_settings.level, cue_settings.ceiling_decibels, cue_settings.source.as_str(), cue_settings.mono), (0.3, -18.0, "wbs_hw1", true));
    let hdmi = &outputs["alsa_output.hdmi"];
    assert_eq!((hdmi.settings.level, hdmi.settings.source.as_str(), hdmi.settings.mute, hdmi.replaced.as_str()), (0.6, "wbs_hw1", true, "wbs_hw1"));
    assert_eq!(outputs["alsa_output.usb"].settings.source, "", "an unknown bus loads as off");
    assert_eq!((cue_settings.dim_decibels, hdmi.settings.dim_decibels), (DIM_DECIBELS, DIM_DECIBELS), "a file from before the DIM DEPTH: 20 decibels");
    let (default_cue, default_outputs) = parse_saved(None);
    assert_eq!(default_cue, Settings::default());
    assert!(default_outputs.is_empty());
}

/// A new output is left as the computer has it: no call goes out, and the knob and MUTE show the computer's. What
/// the operator touched is kept, and nothing else.
#[test]
fn a_new_output_is_passive_until_the_operator_acts() {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    state.present.push(HardwareOutput { sink: "alsa_output.usb".into(), system_level: Some(0.25), system_mute: true, ..Default::default() });
    let reply = status_of(&state);
    assert_eq!((&reply["outputs"][0]["level"], &reply["outputs"][0]["mute"]), (&json!(0.25), &json!(true)));
    let mut output = OutputSettings::default();
    // The calls that bring a fresh output to what the operator holds (output_volume.rs).
    let held_calls = |output: &OutputSettings| {
        let (mut mover, wish) = (output_volume::Mover::default(), output_volume::wish_of(output, false, None));
        std::iter::from_fn(|| mover.step(&wish)).collect::<Vec<_>>()
    };
    assert!(held_calls(&output).is_empty());
    hold(&mut output, &object_from(r#"{"source":"wbs_hw1","ceiling_db":-6,"mono":true}"#), Some(0.25));
    assert!(held_calls(&output).is_empty(), "an input, a ceiling or MONO sets no volume");
    output.settings.dim = true;
    hold(&mut output, &object_from(r#"{"dim":true}"#), Some(0.25));
    assert_eq!(output.settings.level, 0.25, "DIM starts from the computer's volume");
    assert!(matches!(held_calls(&output)[..], [output_volume::Command::Volume(_)]), "the volume only: nothing unmutes");
    output.settings.mute = true;
    assert_eq!(held_calls(&output)[0], output_volume::Command::Mute(true), "a saved mute is always kept, and it comes first");
    state.outputs.insert("alsa_output.usb".into(), output);
    assert_eq!(status_of(&state)["outputs"][0]["level"], json!(0.25));
}

/// An output that nobody set joins the control room: the Tap holds it from now on, and starts from the computer's
/// volume and mute, so nothing gets louder and nothing unmutes.
#[test]
fn a_passive_output_joins_the_room_at_the_computers_volume() {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    state.present.push(HardwareOutput { sink: "alsa_output.usb".into(), system_level: Some(0.25), system_mute: true, ..Default::default() });
    let (room, leader) = control_room_change(&state, &object_from(r#"{"a":"alsa_output.usb"}"#)).unwrap();
    let leader = leader.expect("loudspeaker A has an M475A");
    assert!(room.is_set() && leader.holds_level && leader.holds_mute);
    assert_eq!((leader.settings.level, leader.settings.mute), (0.25, true));
    // A level in the same POST wins (the page's joined level).
    let (_, leader) = control_room_change(&state, &object_from(r#"{"a":"alsa_output.usb","level":0.1}"#)).unwrap();
    assert_eq!(leader.unwrap().settings.level, 0.1);
}

#[test]
fn two_outputs_keep_two_dim_depths() {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    for (sink, depth) in [("alsa_output.hdmi", -10.0), ("alsa_output.usb", -30.0)] {
        state.present.push(HardwareOutput { sink: sink.into(), label: sink.into(), card: "1".into(), card_name: "card".into(), ..Default::default() });
        let mut output = OutputSettings::default();
        apply(&mut output.settings, &object_from(&format!(r#"{{"dim_db":{depth}}}"#)), true).unwrap();
        state.outputs.insert(sink.into(), output);
    }
    let reply = status_of(&state);
    assert_eq!((reply["dim_db"].clone(), reply["dim_range"].clone()), (json!(-20.0), json!([-30.0, -10.0])));
    assert_eq!((reply["outputs"][0]["dim_db"].clone(), reply["outputs"][1]["dim_db"].clone()), (json!(-10.0), json!(-30.0)));
    // Over a restart: what `save` writes, `parse_saved` reads, and a value out of range is clamped.
    let mut written = store::settings_json(&state.outputs["alsa_output.usb"].settings);
    assert_eq!(written["dim_db"], json!(-30.0));
    written["dim_db"] = json!(-99);
    let saved = json!({"dim_db": -15, "outputs": {"alsa_output.usb": written, "alsa_output.hdmi": store::settings_json(&state.outputs["alsa_output.hdmi"].settings)}});
    let (cue_settings, outputs) = parse_saved(Some(&saved));
    assert_eq!((cue_settings.dim_decibels, outputs["alsa_output.hdmi"].settings.dim_decibels, outputs["alsa_output.usb"].settings.dim_decibels), (-15.0, -10.0, -30.0));
}

/// A state with two outputs there, and the M475A of the first one on an input.
fn two_outputs() -> State {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    for sink in ["alsa_output.usb", "alsa_output.hdmi"] {
        state.present.push(HardwareOutput { sink: sink.into(), label: sink.into(), card: "1".into(), card_name: "card".into(), ..Default::default() });
    }
    let mut leader = OutputSettings::default();
    leader.settings.source = "wbs_hw1".into();
    state.outputs.insert("alsa_output.usb".into(), leader);
    state
}

/// Applies a control room POST to a state, as `set_control_room` does, without the sound server.
fn control_room_post(state: &mut State, body: &str) -> Result<(), String> {
    let (room, leader) = control_room_change(state, &object_from(body))?;
    if let Some(leader) = leader {
        state.outputs.insert(room.loudspeakers[0].clone(), leader);
    }
    state.control_room = room;
    Ok(())
}

#[test]
fn the_control_room_takes_two_outputs_and_the_second_follows_the_first() {
    let mut state = two_outputs();
    assert_eq!(status_of(&state)["control_room"]["set"], json!(false), "no room at the start");
    assert!(control_room_post(&mut state, r#"{"level":0.7}"#).is_err(), "no control before loudspeaker A is picked");
    control_room_post(&mut state, r#"{"a":"alsa_output.usb","b":"alsa_output.hdmi","trim_b_db":-4.5}"#).unwrap();
    control_room_post(&mut state, r#"{"level":0.7,"cut_left":true,"playing":"b"}"#).unwrap();
    let reply = status_of(&state);
    let room = &reply["control_room"];
    assert_eq!((room["set"].clone(), room["a"].clone(), room["b"].clone(), room["playing"].clone()), (json!(true), json!("alsa_output.usb"), json!("alsa_output.hdmi"), json!("b")));
    assert_eq!((room["there"].clone(), room["trim_b_db"].clone(), room["level"].clone()), (json!({"a": true, "b": true}), json!(-4.5), json!(0.7)));
    assert_eq!((room["cut_left"].clone(), room["checks"].clone(), room["mono"].clone()), (json!(true), json!(true), json!(false)));
    // The M475A of B shows what it follows, and says its place.
    assert_eq!((reply["outputs"][1]["level"].clone(), reply["outputs"][1]["cut_left"].clone(), reply["outputs"][1]["control_room"].clone()), (json!(0.7), json!(true), json!("b")));
    assert_eq!(reply["outputs"][0]["control_room"], json!("a"));
    // A refused body changes nothing: a key that is not of the room, a bad value, a HEAR with no source.
    let before = (state.control_room.clone(), state.outputs.clone());
    for refused in [r#"{"source":"wbs_hw2"}"#, r#"{"ceiling_db":-6}"#, r#"{"level":"loud"}"#, r#"{"preselect":2}"#, r#"{"trim_a_db":1}"#] {
        assert!(control_room_post(&mut state, refused).is_err(), "{refused}");
    }
    assert_eq!((state.control_room.clone(), state.outputs.clone()), before);
    // NORMAL of the room clears its checks, and never DIM or MUTE.
    control_room_post(&mut state, r#"{"dim":true,"mute":true,"mono":true}"#).unwrap();
    state.settings.mono = true;
    normal_in(&mut state, "control_room");
    let room = status_of(&state)["control_room"].clone();
    assert_eq!((room["checks"].clone(), room["dim"].clone(), room["mute"].clone()), (json!(false), json!(true), json!(true)));
    assert!(state.settings.mono, "NORMAL of the room leaves Cue/HP alone");
    normal_in(&mut state, "all");
    assert!(!state.settings.mono);
}

#[test]
fn four_preselects_are_always_listed_and_a_cleared_one_goes_back_to_input() {
    let mut state = two_outputs();
    let reply = status_of(&state);
    assert_eq!(reply["preselects"].as_array().map(Vec::len), Some(4), "always four entries");
    assert_eq!(reply["preselects"][0]["flow"], json!("wbs-faders-master"), "HEAR 1 is the master at the start");
    assert_eq!((reply["preselect"].clone(), reply["hear"].clone()), (json!(0), json!("input")));
    preselect_flow_in(&mut state, &json!({"number": 2, "flow": "wbs-faders-sub"})).unwrap();
    for refused in [json!({"number": 5, "flow": "x"}), json!({"number": 0, "flow": "x"}), json!({"number": 1}), json!({"number": 1, "flow": "bad\nname"})] {
        assert!(preselect_flow_in(&mut state, &refused).is_err(), "{refused}");
    }
    apply(&mut state.settings, &object_from(r#"{"preselect":2}"#), false).unwrap();
    control_room_post(&mut state, r#"{"a":"alsa_output.usb","preselect":"2"}"#).unwrap();
    assert_eq!(status_of(&state)["control_room"]["hear"], json!("2"));
    preselect_flow_in(&mut state, &json!({"number": 2, "flow": ""})).unwrap();
    assert_eq!((state.settings.preselect, state.outputs["alsa_output.usb"].settings.preselect), (0, 0), "its flow was taken away: back to INPUT");
    // Over a restart: the pre-select and the room are kept, the checks are not.
    state.settings.preselect = 1;
    state.settings.cut_right = true;
    let mut written = store::settings_json(&state.settings);
    written["cut_right"] = json!(true);
    let (cue_settings, _) = parse_saved(Some(&written));
    assert_eq!((cue_settings.preselect, cue_settings.cut_right), (1, false));
}

#[test]
fn status_hears_the_kept_links() {
    let mut state = State::new(Settings::default(), BTreeMap::new());
    state.present.push(HardwareOutput { sink: "alsa_output.usb".into(), label: "USB Audio".into(), card: "1".into(), card_name: "USB".into(), ..Default::default() });
    state.links = vec![("wbs_hw1".into(), "alsa_output.usb".into()), ("wbs_hw2".into(), "alsa_output.hdmi".into())];
    let reply = status_of(&state);
    assert_eq!(reply["outputs"][0]["hears"], json!(["wbs_hw1"]), "only the links to that output");
    state.links.clear();
    assert_eq!(status_of(&state)["outputs"][0]["hears"], json!([]), "the status reads the kept copy, not pactl");
}

#[test]
fn plan_cuts_the_gone_and_restarts_a_changed_input() {
    fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(key, bus)| (key.to_string(), bus.to_string())).collect()
    }
    let running = owned(&[("hp:bt", "wbs_hw2"), ("out:hdmi", "wbs_hw1"), ("out:usb", "wbs_hw1")]);
    let wanted = owned(&[("hp:bt", "wbs_hw2"), ("out:hdmi", "wbs_meter_tap"), ("out:aloop", "wbs_hw1")]);
    let (stop, start) = plan(&running, &wanted);
    assert_eq!(stop, ["out:hdmi", "out:usb"]);
    assert_eq!(start, ["out:hdmi", "out:aloop"]);
    assert_eq!(plan(&wanted, &wanted), (vec![], vec![]));
}
