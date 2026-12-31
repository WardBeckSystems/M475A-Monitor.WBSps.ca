// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The setters of the control room, the HEAR pre-selects and NORMAL (XTM (Ward-Beck XTM console) issue 436): the parts of
//! `POST /api/headphones` that set more than one output.
//!
//! Why a separate file: lib.rs holds the settings and the state; these functions only change them. Used by: lib.rs (`set`).

use super::*;

/// Applies {"normal": "cue" | "control_room" | "all"}: clears MONO and the checks of Cue/HP, of the control room
/// (loudspeaker A; B follows), or of each M475A. It never changes DIM or MUTE.
///
/// Why: one key brings each check back to normal. The feeds read the settings on each block, so nothing restarts.
pub(super) fn set_normal(value: &Value) -> Result<(), String> {
    let which = value.as_str().filter(|word| ["cue", "control_room", "all"].contains(word)).ok_or("normal must be cue, control_room or all")?;
    let mut guard = state();
    normal_in(&mut guard, which);
    save(&guard);
    Ok(())
}

/// Clears MONO and the checks in a state (see `set_normal`). Why: the tests use it without the file.
pub(super) fn normal_in(state: &mut State, which: &str) {
    if which != "control_room" {
        normal(&mut state.settings);
    }
    let leader = state.control_room.loudspeakers[0].clone();
    for (sink, output) in state.outputs.iter_mut() {
        if which == "all" || (which == "control_room" && state.control_room.is_set() && *sink == leader) {
            normal(&mut output.settings);
        }
    }
}

/// Applies {"preselect_flow": {"number": 1-4, "flow": "<MXL (Media eXchange Layer) flow>" | ""}}: the source of one
/// HEAR key, for each M475A. An M475A that hears a key whose flow is taken away goes back to its INPUT.
///
/// Why: the four pre-selects are one list of the Tap, the same in each window and with no page.
pub(super) fn set_preselect_flow(value: &Value) -> Result<(), String> {
    let mut guard = state();
    preselect_flow_in(&mut guard, value)?;
    save(&guard);
    Ok(())
}

/// Sets the flow of one HEAR key in a state (see `set_preselect_flow`). A bad value changes nothing.
pub(super) fn preselect_flow_in(state: &mut State, value: &Value) -> Result<(), String> {
    let number = value.get("number").and_then(Value::as_u64).filter(|number| (1..=PRESELECTS as u64).contains(number)).ok_or("preselect_flow.number must be 1 to 4")? as usize;
    let flow = value.get("flow").and_then(Value::as_str).filter(|name| name.len() <= 200 && !name.chars().any(char::is_control)).ok_or("preselect_flow.flow must be the name of a flow, or \"\"")?;
    state.preselect_flows[number - 1] = flow.to_string();
    if flow.is_empty() {
        let back_to_input = |settings: &mut Settings| {
            if settings.preselect as usize == number {
                settings.preselect = 0;
            }
        };
        back_to_input(&mut state.settings);
        state.outputs.values_mut().for_each(|output| back_to_input(&mut output.settings));
    }
    Ok(())
}

/// The controls of loudspeaker A that a control room POST may set. Its input and its CEILING stay on its own M475A.
const CONTROL_ROOM_CONTROLS: [&str; 9] = ["level", "mute", "dim", "dim_db", "mono", "cut_left", "cut_right", "invert_right", "preselect"];
/// The pause on each side of a change of loudspeakers. Why: the feed that fades out has 40 milliseconds of sound in
/// the sound server; its output is muted only when that has played.
const SWITCH_PAUSE: Duration = Duration::from_millis(60);

/// Gives the control room and the M475A of loudspeaker A as a control room POST asks them. A bad value, a key that
/// is not of the room, or a HEAR that cannot play gives an error, and nothing is changed.
///
/// Why: `set_control_room` and the tests use the same checks.
pub(super) fn control_room_change(state: &State, data: &serde_json::Map<String, Value>) -> Result<(ControlRoom, Option<OutputSettings>), String> {
    let mut known = state.present_sinks();
    known.extend(state.outputs.keys().cloned());
    let room = control_room::apply(&state.control_room, data, &known)?;
    let controls: serde_json::Map<String, Value> = data.iter().filter(|(key, _)| !control_room::ROOM_KEYS.contains(&key.as_str())).map(|(key, value)| (key.clone(), value.clone())).collect();
    if let Some(unknown) = controls.keys().find(|key| !CONTROL_ROOM_CONTROLS.contains(&key.as_str())) {
        return Err(format!("{unknown} is not a control of the control room"));
    }
    if !room.is_set() {
        return if controls.is_empty() { Ok((room, None)) } else { Err("pick loudspeaker A first".into()) };
    }
    let mut leader = state.outputs.get(&room.loudspeakers[0]).cloned().unwrap_or_default();
    hold_for_room(&mut leader, state.present.iter().find(|present| present.sink == room.loudspeakers[0]));
    apply(&mut leader.settings, &controls, true)?;
    match preselect::refusal(&leader.settings, &state.preselect_flows) {
        Some(words) => Err(words),
        None => Ok((room, Some(leader))),
    }
}

/// Applies {"control_room": {…}}: the two outputs, the trims, which pair plays, and the controls of the room.
///
/// A change of the pair that plays: both feeds go to zero (10 milliseconds), the old output is muted, the new one
/// gets its volume and opens, and then its feed comes up. So the two pairs are never open together, and nothing clicks.
///
/// Why: the room module and the parameters set the control room through it.
pub(super) fn set_control_room(value: &Value) -> Result<(), String> {
    let data = value.as_object().ok_or("control_room must be an object")?;
    let (before, after, leader, present, glide) = {
        let guard = state();
        let (after, leader) = control_room_change(&guard, data)?;
        let dim_only = ["dim", "dim_db"].iter().any(|key| data.contains_key(*key)) && !data.contains_key("level");
        (guard.control_room.clone(), after, leader, guard.present_sinks(), dim_only)
    };
    let switching = before.is_set() && before.playing_now(&present) != after.playing_now(&present);
    if switching && !wbs_common::dry_run() {
        state().control_room.open = false;
        thread::sleep(SWITCH_PAUSE);
    }
    {
        let mut guard = state();
        if let Some(leader) = leader {
            guard.outputs.insert(after.loudspeakers[0].clone(), leader);
        }
        // Loudspeaker B is held by the room too (it is muted while A plays).
        if after.is_set() && !after.loudspeakers[1].is_empty() {
            let system = guard.present.iter().find(|present| present.sink == after.loudspeakers[1]).cloned();
            hold_for_room(guard.outputs.entry(after.loudspeakers[1].clone()).or_default(), system.as_ref());
        }
        guard.control_room = ControlRoom { open: !switching, ..after.clone() };
        save(&guard);
    }
    // Each output that was or is in the room: a pair that left the room is its own M475A again.
    let mut touched: Vec<&String> = before.loudspeakers.iter().chain(after.loudspeakers.iter()).filter(|sink| !sink.is_empty()).collect();
    touched.dedup();
    for sink in touched {
        apply_volume(sink, glide && !switching);
    }
    if switching {
        if !wbs_common::dry_run() {
            thread::sleep(SWITCH_PAUSE);
        }
        state().control_room.open = true;
        wbs_log::information("headphones", &format!("control room: loudspeakers {}", control_room::PLACES[after.playing.min(1)].to_uppercase()));
    }
    Ok(())
}
