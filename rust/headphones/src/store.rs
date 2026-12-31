// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The settings of the M475As in headphones.json, beside the Tap's log.
//!
//! Why a separate file: the file format (with the old top-level keys of Cue/HP) is a different job from the API (Application Programming Interface) and
//! the feeds. lib.rs uses `load` (at the first state) and `save`. watch.rs uses `save`.

use super::{control_room, preselect, ControlRoom, OutputSettings, Settings, State, PRESELECTS, CEILING_MAXIMUM, CEILING_MINIMUM, DIM_MAXIMUM, DIM_MINIMUM, SOURCES};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Gives the path of headphones.json (beside the log). Why: `load` and `save` must use the same file.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("headphones.json")
}

/// Reads the settings of one M475A from its saved JSON (JavaScript Object Notation). A missing or bad value gives the
/// default from `defaults`.
///
/// Why: an old or damaged file must not stop the M475A.
fn settings_from(saved: Option<&Value>, defaults: Settings, may_be_off: bool) -> Settings {
    let number = |key: &str, fallback: f64| saved.and_then(|object| object.get(key)).and_then(Value::as_f64).unwrap_or(fallback);
    let flag = |key: &str, fallback: bool| saved.and_then(|object| object.get(key)).and_then(Value::as_bool).unwrap_or(fallback);
    let source = saved
        .and_then(|object| object.get("source"))
        .and_then(Value::as_str)
        .filter(|name| (may_be_off && name.is_empty()) || SOURCES.iter().any(|(bus, _)| bus == name))
        .map(String::from);
    Settings {
        level: number("level", defaults.level).clamp(0.0, 1.0),
        ceiling_decibels: number("ceiling_db", defaults.ceiling_decibels).clamp(CEILING_MINIMUM, CEILING_MAXIMUM),
        follow: flag("follow", defaults.follow),
        source: source.unwrap_or(defaults.source),
        mute: flag("mute", defaults.mute),
        mono: flag("mono", defaults.mono),
        dim: flag("dim", defaults.dim),
        // A file from before the DIM DEPTH has no "dim_db": 20 decibels, as it was. A saved value is clamped.
        dim_decibels: number("dim_db", defaults.dim_decibels).clamp(DIM_MINIMUM, DIM_MAXIMUM),
        soft_start: flag("soft_start", defaults.soft_start),
        solo_in: saved.and_then(|object| object.get("solo_in")).and_then(Value::as_bool).or(defaults.solo_in),
        // The pre-select is kept: after a restart the same HEAR key (a file from before it: INPUT).
        preselect: saved.and_then(|object| object.get("preselect")).and_then(Value::as_u64).filter(|number| *number <= PRESELECTS as u64).unwrap_or(0) as u8,
        // The checks are never saved: after a restart each M475A is normal (checks.rs).
        cut_left: false,
        cut_right: false,
        invert_right: false,
    }
}

/// Reads the saved file: the Cue/HP settings (top-level keys, as before) and the settings of each output (under
/// "outputs").
///
/// Why: the old files still load, and an output that comes back finds its M475A as before.
pub fn parse_saved(saved: Option<&Value>) -> (Settings, BTreeMap<String, OutputSettings>) {
    let cue_settings = settings_from(saved, Settings::default(), false);
    let outputs = saved
        .and_then(|object| object.get("outputs"))
        .and_then(Value::as_object)
        .map(|by_sink| {
            by_sink
                .iter()
                .map(|(sink, output)| {
                    let replaced = output.get("replaced").and_then(Value::as_str).filter(|name| SOURCES.iter().any(|(bus, _)| bus == name)).unwrap_or("").to_string();
                    let held = |key: &str| output.get(key).and_then(Value::as_bool).unwrap_or(false);
                    (sink.clone(), OutputSettings { settings: settings_from(Some(output), OutputSettings::default().settings, true), replaced, holds_level: held("level_held"), holds_mute: held("mute_held") })
                })
                .collect()
        })
        .unwrap_or_default();
    (cue_settings, outputs)
}

/// Reads headphones.json. A missing file gives the defaults. Why: the first state uses it.
pub(super) fn load() -> (Settings, BTreeMap<String, OutputSettings>) {
    let saved: Option<Value> = std::fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str(&text).ok());
    parse_saved(saved.as_ref())
}

/// Reads the control room and the flows of HEAR 1 to 4 from headphones.json. A missing file, or a file from before
/// them, gives no room and the default flows. Why: the first state uses it.
pub(super) fn load_room() -> (ControlRoom, [String; PRESELECTS]) {
    let saved: Option<Value> = std::fs::read_to_string(file()).ok().and_then(|text| serde_json::from_str(&text).ok());
    (control_room::parse_saved(saved.as_ref()), preselect::parse_saved(saved.as_ref()))
}

/// Gives the JSON of one M475A's settings. Why: `save` writes Cue/HP and each output in the same form.
pub(super) fn settings_json(settings: &Settings) -> Value {
    let mut saved = json!({"level": settings.level, "ceiling_db": settings.ceiling_decibels, "follow": settings.follow, "source": settings.source, "mute": settings.mute, "mono": settings.mono, "dim": settings.dim, "dim_db": settings.dim_decibels, "soft_start": settings.soft_start, "preselect": settings.preselect});
    // Only a SOLO IN key that was pressed: an older file, and a module that nobody set, save what they saved before.
    if let Some(follows) = settings.solo_in {
        saved["solo_in"] = json!(follows);
    }
    saved
}

/// Writes the settings of Cue/HP and of each output to headphones.json.
///
/// Why: the M475As must come back as the user left them after the Tap restarts.
pub(super) fn save(state: &State) {
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let mut saved = settings_json(&state.settings);
    let outputs: serde_json::Map<String, Value> = state
        .outputs
        .iter()
        .map(|(sink, output)| {
            let mut output_value = settings_json(&output.settings);
            output_value["replaced"] = json!(output.replaced);
            (output_value["level_held"], output_value["mute_held"]) = (json!(output.holds_level), json!(output.holds_mute));
            (sink.clone(), output_value)
        })
        .collect();
    saved["outputs"] = Value::Object(outputs);
    saved["control_room"] = control_room::saved_json(&state.control_room);
    saved["preselect_flows"] = json!(state.preselect_flows);
    let _ = std::fs::write(path, serde_json::to_string_pretty(&saved).unwrap_or_default());
}
