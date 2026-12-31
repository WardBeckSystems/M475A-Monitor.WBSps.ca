// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The host's sinks: the headphones and the hardware outputs among them, the output volume, and the plain hardware
//! output links.
//!
//! Why a separate file: reading and setting PipeWire / PulseAudio sinks is a different job from the settings and
//! the feeds. lib.rs (the API (Application Programming Interface)) and watch.rs (the watcher) use it.

use super::{knob_decibels, OutputSettings, Settings, DIM_DECIBELS};
use serde_json::Value;
use wbs_common::pactl::run_command;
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

/// Gives the headphones among `pactl -f json list sinks`: Bluetooth outputs, and ALSA (Advanced Linux Sound Architecture) outputs on a
/// headphones port.
///
/// Why: the watcher feeds Cue/HP only to headphones.
pub fn find(sinks: &[Value]) -> Vec<Phones> {
    let text = |sink: &Value, key: &str| sink.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    sinks
        .iter()
        .filter_map(|sink| {
            let name = text(sink, "name");
            if name.starts_with("bluez_output.") {
                return Some(Phones { sink: name, label: text(sink, "description"), kind: "bluetooth" });
            }
            // Wired: only while the card plays through its headphones port (the jack is in).
            let port = text(sink, "active_port").to_lowercase();
            (name.starts_with("alsa_output.") && port.contains("headphone"))
                .then(|| Phones { sink: name, label: text(sink, "description"), kind: "wired" })
        })
        .collect()
}

/// Gives the raw pactl volume of a hardware output from its M475A: the wheel (knob_decibels, the bottom off) and DIM.
///
/// The value is absolute, because "-20dB" is a step down in pactl. 65536 = 0 decibels, on the cubic scale:
/// decibels = 60·log10(volume/65536).
///
/// Why: the wheel sets the output's own volume, so that each sound on the output follows.
pub fn sink_volume_argument(settings: &Settings) -> String {
    match knob_decibels(settings.level) {
        None => "0".into(),
        Some(knob) => format!("{}", (65536.0 * 10f64.powf((knob + if settings.dim { DIM_DECIBELS } else { 0.0 }) / 60.0)).round() as u32),
    }
}
/// Gives the `pactl` calls that bring a sink to what the operator set on its M475A: the volume only when the operator
/// set the level or DIM, the mute only when the operator muted or unmuted (a saved mute is always kept: it is the safe
/// way). An output that nobody set gets no call.
///
/// Why: a new module must never make sound louder or unmute anything by itself.
pub(super) fn held_calls(sink: &str, output: &OutputSettings) -> Vec<[String; 4]> {
    let call = |verb: &str, value: String| ["pactl".to_string(), verb.to_string(), sink.to_string(), value];
    let mut calls = Vec::new();
    if output.holds_level {
        calls.push(call("set-sink-volume", sink_volume_argument(&output.settings)));
    }
    if output.holds_mute || output.settings.mute {
        calls.push(call("set-sink-mute", if output.settings.mute { "1" } else { "0" }.to_string()));
    }
    calls
}

/// Sets the volume and the mute of a sink as far as the operator set them (`held_calls`). It logs a warning when pactl
/// fails. A dry run does nothing.
///
/// Why: an output's wheel, DIM and MUTE act on the output itself.
pub(super) fn sink_volume(sink: &str, output: &OutputSettings) {
    if wbs_common::dry_run() {
        return;
    }
    for call in held_calls(sink, output) {
        let (status, _, error) = run_command(&call.each_ref().map(String::as_str));
        if status != 0 {
            wbs_log::warn("headphones", &format!("{sink}: {} {}: {error}", call[1], call[3]));
        }
    }
}

/// A hardware output on the host: a sink of a real sound card that is not headphones and not a Tap bus.
///
/// Why: each one gets its own M475A.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HardwareOutput {
    /// The name of the sink on the host.
    pub sink: String,
    /// The description of the sink.
    pub label: String,
    /// The id of its sound card.
    pub card: String,
    /// The name of its sound card.
    pub card_name: String,
    /// The volume that the computer has for it now, as a knob position (None: the sound server did not say).
    pub system_level: Option<f64>,
    /// The computer has it muted now.
    pub system_mute: bool,
}

/// Tells if a sink of `pactl -f json list sinks` is a real sound card's: an ALSA (Advanced Linux Sound Architecture)
/// device that is not the ALSA loopback card. A null, loopback, combine, filter or network sink is not one.
///
/// Why: only a physical output gets an M475A (the user, 2026-12-31: "One should be created for every physical hardware
/// output").
fn is_physical(sink: &Value) -> bool {
    let property = |key: &str| sink["properties"][key].as_str().unwrap_or("");
    property("device.api") == "alsa" && property("alsa.driver_name") != "snd_aloop"
}

/// Gives the computer's own volume of a sink as a knob position (the taper of `sink_volume_argument`), from its first
/// channel.
///
/// Why: the knob of an output that the operator has not set shows what the computer has.
fn system_level(sink: &Value) -> Option<f64> {
    let volume = sink["volume"].as_object()?.values().next()?["value"].as_f64()?;
    Some(if volume <= 0.0 { 0.0 } else { (1.0 + 60.0 * (volume / 65536.0).log10() / 60.0).clamp(0.0, 1.0) })
}

/// Gives the hardware outputs among `pactl -f json list sinks` that get their own M475A: each physical sink (one for each
/// sink, so a multichannel device in one profile is one) except the Tap's buses (`wbs_*`), the XTM's (Ward-Beck XTM
/// console's) sinks (`XTM_*`) and the headphones (the Cue/HP M475A feeds those).
///
/// Why: the watcher and the face show one M475A for each of them.
pub fn outputs_of(sinks: &[Value], phones: &[Phones]) -> Vec<HardwareOutput> {
    let text = |sink: &Value, key: &str| sink.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let property = |sink: &Value, key: &str| sink.get("properties").and_then(|properties| properties.get(key)).and_then(Value::as_str).unwrap_or("").to_string();
    sinks
        .iter()
        .filter_map(|sink_value| {
            let sink = text(sink_value, "name");
            let skip = !is_physical(sink_value) || sink.is_empty() || sink.starts_with("wbs_") || sink.starts_with("XTM_") || phones.iter().any(|found| found.sink == sink);
            (!skip).then(|| HardwareOutput { label: text(sink_value, "description"), card: property(sink_value, "alsa.card"), card_name: property(sink_value, "alsa.card_name"), system_level: system_level(sink_value), system_mute: sink_value["mute"].as_bool().unwrap_or(false), sink })
        })
        .collect()
}

/// Gives the Tap bus that each hardware output hears through a plain hardware output link: (bus, sink), for example
/// ("wbs_hw1", sink).
///
/// Why: the status shows what an output hears, and the M475A takes these links over.
pub(super) fn raw_links() -> Vec<(String, String)> {
    let modules = run_command(&["pactl", "list", "short", "modules"]).1;
    services::hardware().loopbacks(&modules)
        .into_iter()
        .filter_map(|(_, source, sink, _)| source.strip_suffix(".monitor").map(|bus| (bus.to_string(), sink)))
        .collect()
}
