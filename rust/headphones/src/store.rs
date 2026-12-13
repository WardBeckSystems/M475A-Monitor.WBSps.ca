// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The settings of the M475As in headphones.json, beside the Tap's log.
//!
//! Why a separate file: the file format (with the old top-level keys of Cue/HP) is a different job from the API and
//! the feeds. lib.rs uses `load` (at the first state) and `save`. watch.rs uses `save`.

use super::{OutSettings, Settings, State, CEILING_MAX, CEILING_MIN, SOURCES};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Gives the path of headphones.json (beside the log). Why: `load` and `save` must use the same file.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("headphones.json")
}

/// Reads the settings of one M475A from its saved JSON. A missing or bad value gives the default `d`.
///
/// Why: an old or damaged file must not stop the M475A.
fn settings_from(v: Option<&Value>, d: Settings, may_be_off: bool) -> Settings {
    let f = |k: &str, dflt: f64| v.and_then(|v| v.get(k)).and_then(Value::as_f64).unwrap_or(dflt);
    let b = |k: &str, dflt: bool| v.and_then(|v| v.get(k)).and_then(Value::as_bool).unwrap_or(dflt);
    let source = v
        .and_then(|v| v.get("source"))
        .and_then(Value::as_str)
        .filter(|s| (may_be_off && s.is_empty()) || SOURCES.iter().any(|(b, _)| b == s))
        .map(String::from);
    Settings {
        level: f("level", d.level).clamp(0.0, 1.0),
        ceiling_db: f("ceiling_db", d.ceiling_db).clamp(CEILING_MIN, CEILING_MAX),
        follow: b("follow", d.follow),
        source: source.unwrap_or(d.source),
        mute: b("mute", d.mute),
        mono: b("mono", d.mono),
        dim: b("dim", d.dim),
        soft_start: b("soft_start", d.soft_start),
    }
}

/// Reads the saved file: the Cue/HP settings (top-level keys, as before) and the settings of each output (under
/// "outputs").
///
/// Why: the old files still load, and an output that comes back finds its M475A as before.
pub fn parse_saved(v: Option<&Value>) -> (Settings, BTreeMap<String, OutSettings>) {
    let hp = settings_from(v, Settings::default(), false);
    let outs = v
        .and_then(|v| v.get("outputs"))
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(sink, o)| {
                    let replaced = o.get("replaced").and_then(Value::as_str).filter(|s| SOURCES.iter().any(|(b, _)| b == s)).unwrap_or("").to_string();
                    (sink.clone(), OutSettings { settings: settings_from(Some(o), OutSettings::default().settings, true), replaced })
                })
                .collect()
        })
        .unwrap_or_default();
    (hp, outs)
}

/// Reads headphones.json. A missing file gives the defaults. Why: the first state uses it.
pub(super) fn load() -> (Settings, BTreeMap<String, OutSettings>) {
    let v: Option<Value> = std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok());
    parse_saved(v.as_ref())
}

/// Gives the JSON of one M475A's settings. Why: `save` writes Cue/HP and each output in the same form.
fn settings_json(s: &Settings) -> Value {
    json!({"level": s.level, "ceiling_db": s.ceiling_db, "follow": s.follow, "source": s.source, "mute": s.mute, "mono": s.mono, "dim": s.dim, "soft_start": s.soft_start})
}

/// Writes the settings of Cue/HP and of each output to headphones.json.
///
/// Why: the M475As must come back as the user left them after the Tap restarts.
pub(super) fn save(g: &State) {
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut v = settings_json(&g.settings);
    let outs: serde_json::Map<String, Value> = g
        .outputs
        .iter()
        .map(|(k, o)| {
            let mut j = settings_json(&o.settings);
            j["replaced"] = json!(o.replaced);
            (k.clone(), j)
        })
        .collect();
    v["outputs"] = Value::Object(outs);
    let _ = std::fs::write(f, serde_json::to_string_pretty(&v).unwrap_or_default());
}
