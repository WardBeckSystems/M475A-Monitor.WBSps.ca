// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The host's sinks: the headphones and the hardware outputs among them, the output volume, and the plain HW OUT
//! links.
//!
//! Why a separate file: reading and setting PipeWire / PulseAudio sinks is a different job from the settings and
//! the feeds. lib.rs (the API) and watch.rs (the watcher) use it.

use super::{knob_db, Settings, DIM_DB};
use serde_json::Value;
use wbs_common::pactl::run_cmd;
use wbs_plugin::services;

/// A connected pair of headphones. Why: the Cue/HP M475A feeds each pair.
#[derive(Clone, Debug, PartialEq)]
pub struct Phones {
    /// The name of the sink on the host.
    pub sink: String,
    /// The name that the face shows.
    pub label: String,
    /// "bluetooth" | "wired"
    pub kind: &'static str,
}

/// Gives the headphones among `pactl -f json list sinks`: Bluetooth outputs, and ALSA outputs on a headphones port.
///
/// Why: the watcher feeds Cue/HP only to headphones.
pub fn find(sinks: &[Value]) -> Vec<Phones> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    sinks
        .iter()
        .filter_map(|v| {
            let name = s(v, "name");
            if name.starts_with("bluez_output.") {
                return Some(Phones { sink: name, label: s(v, "description"), kind: "bluetooth" });
            }
            // Wired: only while the card plays through its headphones port (the jack is in).
            let port = s(v, "active_port").to_lowercase();
            (name.starts_with("alsa_output.") && port.contains("headphone"))
                .then(|| Phones { sink: name, label: s(v, "description"), kind: "wired" })
        })
        .collect()
}

/// Gives the raw pactl volume of a hardware output from its M475A: the wheel (knob_db, the bottom off) and DIM.
///
/// The value is absolute, because "-20dB" is a step down in pactl. 65536 = 0 dB, on the cubic scale:
/// dB = 60·log10(v/65536).
///
/// Why: the wheel sets the output's own volume, so that each sound on the output follows.
pub fn sink_vol_arg(s: &Settings) -> String {
    match knob_db(s.level) {
        None => "0".into(),
        Some(k) => format!("{}", (65536.0 * 10f64.powf((k + if s.dim { DIM_DB } else { 0.0 }) / 60.0)).round() as u32),
    }
}
/// Sets the volume and the mute of a sink from its M475A. It logs a warning when pactl fails. A dry run does nothing.
///
/// Why: an output's wheel, DIM and MUTE act on the output itself.
pub(super) fn sink_volume(sink: &str, s: &Settings) {
    if wbs_common::dry_run() {
        return;
    }
    let v = sink_vol_arg(s);
    let (a, _, e) = run_cmd(&["pactl", "set-sink-volume", sink, &v]);
    let (b, _, e2) = run_cmd(&["pactl", "set-sink-mute", sink, if s.mute { "1" } else { "0" }]);
    if a != 0 || b != 0 {
        wbs_log::warn("headphones", &format!("{sink}: volume {v}: {e}{e2}"));
    }
}

/// A hardware output on the host: a sound card sink that is not headphones and not a Tap bus.
///
/// Why: each one gets its own M475A.
#[derive(Clone, Debug, PartialEq)]
pub struct HwOut {
    /// The name of the sink on the host.
    pub sink: String,
    /// The description of the sink.
    pub label: String,
    /// The id of its sound card.
    pub card: String,
    /// The name of its sound card.
    pub card_name: String,
}

/// Gives the hardware outputs among `pactl -f json list sinks` that get their own M475A: each sink except the Tap's
/// buses (`wbs_*`), the XTM's sinks (`XTM_*`) and the headphones (the Cue/HP M475A feeds those).
///
/// Why: the watcher and the face show one M475A for each of them.
pub fn outputs_of(sinks: &[Value], phones: &[Phones]) -> Vec<HwOut> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let prop = |v: &Value, k: &str| v.get("properties").and_then(|p| p.get(k)).and_then(Value::as_str).unwrap_or("").to_string();
    sinks
        .iter()
        .filter_map(|v| {
            let sink = s(v, "name");
            let skip = sink.is_empty() || sink.starts_with("wbs_") || sink.starts_with("XTM_") || phones.iter().any(|p| p.sink == sink);
            (!skip).then(|| HwOut { label: s(v, "description"), card: prop(v, "alsa.card"), card_name: prop(v, "alsa.card_name"), sink })
        })
        .collect()
}

/// Gives the Tap bus that each hardware output hears through a plain HW OUT link: (bus, sink), for example
/// ("wbs_hw1", sink).
///
/// Why: the status shows what an output hears, and the M475A takes these links over.
pub(super) fn raw_links() -> Vec<(String, String)> {
    let mods = run_cmd(&["pactl", "list", "short", "modules"]).1;
    services::hardware().loopbacks(&mods)
        .into_iter()
        .filter_map(|(_, src, sink, _)| src.strip_suffix(".monitor").map(|b| (b.to_string(), sink)))
        .collect()
}
