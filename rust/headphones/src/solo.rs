// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The solo input of an M475A: SOLO ASSIGN (OFF, DIRECT or LOGIC), the request of a LOGIC program (`solo_control`), and
//! what the module does for a solo now (XTM (Ward-Beck XTM console) issue 452).
//!
//! The rule itself is `wbs_rackio::listen::solo_now`: every monitor module of the Tap asks the same rule. This file
//! joins it to the M475A:
//!
//! - SOLO ASSIGN is a setting. It is saved in headphones.json, and it is not in a snapshot. At the start the Cue/HP
//!   M475A is DIRECT and the M475A of each other output is OFF. An older file with "solo_in" loads: true is DIRECT,
//!   false is OFF.
//! - A request is kept in memory only, one for each M475A. Only LOGIC may send it: the client of the POST is
//!   `logic:<program identifier>`. It counts only while SOLO ASSIGN is LOGIC and that program is ARMED.
//! - MUTE and DIM of a request are joined with the operator's own keys: either is enough, and the operator's keys are
//!   never written. They count only while a trigger is on.
//! - The INPUT of the module is never written.
//!
//! API (Application Programming Interface), in POST /api/headphones ("sink" picks an output, as for each other key):
//! - {"solo_assign": "off" | "direct" | "logic"}
//! - {"solo_control": "off" | "pfl" | "afl", "solo_dim": false, "solo_mute": false}: one whole request of a program.
//! - GET gives "solo_assign" and "solo": {"control", "heard", "by", "pfl", "afl", "dim", "mute"} for Cue/HP and in
//!   each output. "control": what the program asked (null: no request). "heard": the bus that the feed plays now
//!   (null: its own source). "by": "off", "direct", "logic" or "fallback" (LOGIC with no ARMED program: as DIRECT).
//!   "pfl", "afl": the triggers of the console.
//!
//! Why a separate file: the solo input is one job, apart from the feeds (watch.rs) and the settings (lib.rs).

use super::Settings;
use serde_json::{json, Map, Value};
use wbs_rackio::listen::{ListenBus, SoloAssign, SoloNow, SoloRequest, SoloWatch};

/// The key of the Cue/HP M475A in the requests. An output has its sink name.
pub(crate) const CUE_KEY: &str = "";
/// The start of the client name of a LOGIC program: `logic:<program identifier>`.
const LOGIC_CLIENT: &str = "logic:";

/// Gives SOLO ASSIGN of an M475A: what was set, else DIRECT for Cue/HP and OFF for each other output.
///
/// Why: the feed, the face and GET /api/headphones must agree.
pub(crate) fn assign_of(is_cue: bool, settings: &Settings) -> SoloAssign {
    settings.solo_assign.unwrap_or(if is_cue { SoloAssign::Direct } else { SoloAssign::Off })
}

/// Applies "solo_assign" of a POST body, or "solo_in" of an older face (true: DIRECT, false: OFF).
pub(crate) fn apply_assign(updated: &mut Settings, data: &Map<String, Value>) -> Result<(), String> {
    if let Some(value) = data.get("solo_assign") {
        updated.solo_assign = Some(value.as_str().and_then(SoloAssign::from_name).ok_or("solo_assign must be off, direct or logic")?);
    } else if let Some(value) = data.get("solo_in") {
        let follows = value.as_bool().ok_or("solo_in must be true or false")?;
        updated.solo_assign = Some(if follows { SoloAssign::Direct } else { SoloAssign::Off });
    }
    Ok(())
}

/// Reads SOLO ASSIGN from the saved settings of one M475A: "solo_assign", else "solo_in" of an older file.
pub(crate) fn saved_assign(saved: Option<&Value>) -> Option<SoloAssign> {
    let object = saved?;
    let named = object.get("solo_assign").and_then(Value::as_str).and_then(SoloAssign::from_name);
    named.or_else(|| object.get("solo_in").and_then(Value::as_bool).map(|follows| if follows { SoloAssign::Direct } else { SoloAssign::Off }))
}

/// Reads one request from a POST body, for the client `client`.
///
/// Why: only LOGIC may send a request, so that a page or a script cannot move a monitor behind the operator.
pub(crate) fn request_from(data: &Map<String, Value>, client: &str) -> Result<SoloRequest, String> {
    let program = client.strip_prefix(LOGIC_CLIENT).filter(|program| !program.is_empty()).ok_or("solo_control: only an ARMED program of LOGIC may send it")?;
    let word = data.get("solo_control").and_then(Value::as_str).ok_or("solo_control must be off, pfl or afl")?;
    let bus = match word {
        "off" => None,
        name => Some(ListenBus::from_name(name).ok_or("solo_control must be off, pfl or afl")?),
    };
    let flag = |key: &str| data.get(key).map_or(Ok(false), |value| value.as_bool().ok_or(format!("{key} must be true or false")));
    Ok(SoloRequest { bus, dim: flag("solo_dim")?, mute: flag("solo_mute")?, program: program.to_string() })
}

/// Gives the key of the M475A that a POST body names: its "sink", or `CUE_KEY`.
pub(crate) fn key_from(data: &Map<String, Value>) -> Result<String, String> {
    match data.get("sink") {
        None | Some(Value::Null) => Ok(CUE_KEY.to_string()),
        Some(value) => value.as_str().filter(|name| !name.is_empty()).map(String::from).ok_or("sink must be a hardware output name".into()),
    }
}

/// Gives the settings that the feed of a Cue/HP M475A plays with: the operator's own MUTE and DIM, joined with what
/// the program asks now.
pub(crate) fn joined(settings: &Settings, now: &SoloNow) -> Settings {
    Settings { mute: settings.mute || now.mute, dim: settings.dim || now.dim, ..settings.clone() }
}

/// Gives the gain that the program's MUTE and DIM put on the feed of an output (linear). The operator's own DIM is
/// the volume of the output already, so a DIM that is on is not made twice.
///
/// Why: the feed of an output runs at unity (its wheel, DIM and MUTE are the volume of the output), and the
/// operator's keys must stay as they are.
pub(crate) fn output_gain(settings: &Settings, now: &SoloNow) -> f32 {
    if now.mute {
        0.0
    } else if now.dim && !settings.dim {
        10f32.powf(settings.dim_decibels as f32 / 20.0)
    } else {
        1.0
    }
}

/// Gives "solo" of GET /api/headphones for one M475A. `heard`: the bus that its feed plays now.
pub(crate) fn status(watch: &SoloWatch, assign: SoloAssign, request: Option<&SoloRequest>, heard: Option<&String>) -> Value {
    let now = watch.now(assign, request);
    let active = watch.active();
    json!({
        "control": request.map(|request| request.bus.map_or("off", ListenBus::name)),
        "heard": heard,
        "by": now.by.name(),
        "pfl": active.before_fader,
        "afl": active.after_fader,
        "dim": now.dim,
        "mute": now.mute,
    })
}

#[cfg(test)]
#[path = "solo_tests.rs"]
mod tests;
