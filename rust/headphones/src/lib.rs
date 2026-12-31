// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The M475A monitors: headphones on Cue/HP (hardware output 2), and one M475A for each other hardware output. The listener's
//! ears are protected.
//!
//! Why: the user must listen safely on headphones and on each output of the machine (user, 2026-12-01: each output
//! is protected by its M475A). The Settings check box MONITOR OVERLOAD PROTECTION (`soft_start`) is the soft start.
//!
//! Cue/HP: the Tap feeds each connected pair of headphones from the Cue/HP bus (`wbs_hw2.monitor`). Headphones are
//! Bluetooth headphones (`bluez_output.*`) and the wired jack (an ALSA (Advanced Linux Sound Architecture) card whose active port is its headphones port,
//! counted only while the jack is plugged in). Each feed:
//! - follows the headphones: it starts when they connect and stops when they go.
//! - starts safe: from SAFE_DECIBELS, it fades up to the HP knob in RAMP_SECONDS seconds. It does this each time, and again when
//!   its source comes back after QUIET_SECONDS of silence (a browser tab closed and opened again). This is the soft start.
//!   It is on until the user clears it, and it applies to each M475A.
//! - is pinned to its headphones (`node.dont-reconnect`): when they go, the feed stops. It never moves to the
//!   speakers. With no headphones, Cue/HP is silent.
//! - is limited: the gain of the HP knob, then a peak limiter at the ceiling (the user sets it, −12 dBFS (decibels relative to full scale) at the
//!   start), then a hard clamp at the ceiling. Nothing louder reaches the ears.
//!
//! The panel is the M475A stereo monitor module: an input selector (five interlocked keys), the level knob, MUTE and
//! MONO.
//!
//! Each other hardware output of the host (each sound card sink, also the hot-plugged ones) gets its own M475A
//! (`outputs`): the same input selector, knob, MUTE, MONO and CEILING. It feeds that output through the same fade-in
//! and limiter. Its input starts off: it plays nothing until the user pushes a key. When the selected bus already
//! reaches the output through a plain hardware output link, the M475A takes that link over (no double feed). It gives the link
//! back when it lets go. The settings are kept for each sink, so an output that comes back finds its M475A as before.
//!
//! An output that the operator has not set is passive: the Tap leaves the computer's own volume and mute as they are,
//! and the knob and MUTE show them. A virtual, loopback or network sink has no M475A (sinks.rs).
//!
//! This file holds the settings, the state, the API (Application Programming Interface) and the start. Other files:
//! - sinks.rs: the headphones and the hardware outputs among the host's sinks.
//! - output_volume.rs: the volume of each hardware output (the one place that sets it; DIM moves in small steps).
//! - dsp.rs: the fade-in, the gain glide and the peak limiter.
//! - watch.rs: the watcher and the feed threads.
//! - listen.rs: the PFL (pre-fader listen) and AFL (after-fader listen) bus of a console, in front of the programme.
//! - store.rs: the settings in headphones.json.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/headphones: {"level", "ceiling_db", "follow", "source", "mute", "mono", "dim", "dim_db", "dim_range",
//!   "sources", "headphones", "peak_db", "outputs": [{"sink", "label", "card", "card_name", "level", "ceiling_db",
//!   "source", "mute", "mono", "dim", "dim_db", "hears", "feeding", "ramping", "peak_db"}]}. "listen" (beside "source",
//!   and in each output): "pfl" or "afl" while the feed plays that bus of the console in place of its source, else
//!   null. "solo_in" (beside "source", and in each output): the module follows the console's PFL and AFL (SOLO IN).
//! - POST /api/headphones (Cue/HP): {"level": 0-1, "ceiling_db": -24…0, "follow", "source": bus, "mute", "mono",
//!   "dim", "dim_db": -30…-10, "soft_start", "solo_in"}
//! - POST /api/headphones (an output): {"sink": "<output>", "level", "ceiling_db", "source": bus | "" (off), "mute",
//!   "mono", "dim", "dim_db", "solo_in"}
//!
//! The crosspoints that it takes over and gives back belong to apps/hardware, through `services::hardware()`.

mod dsp;
mod listen;
mod output_volume;
mod plugin;
mod sinks;
mod store;
mod watch;
pub use dsp::{ramp_decibels, GainGlide, Limiter};
pub use output_volume::{volume_steps, Command, Mover, Wish};
pub use plugin::plug;
pub use sinks::{find, outputs_of, sink_volume_argument, HardwareOutput, Phones};
pub use store::parse_saved;

use serde_json::{json, Value};
use sinks::raw_links;
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use store::{load, save};
use watch::reconcile;

use wbs_plugin::services;

/// The level where a feed starts, in decibels, before it fades up to the knob. Why: the soft start protects the ears.
pub const SAFE_DECIBELS: f64 = -40.0;
/// The time of the fade-in, in seconds.
pub const RAMP_SECONDS: f64 = 3.0;
/// The level of silence: each sample under −80 dBFS.
///
/// Why: when the source comes back after QUIET_SECONDS of silence, the feed starts soft again.
pub const QUIET: f32 = 1e-4;
/// The time of silence after which the feed starts soft again, in seconds.
pub const QUIET_SECONDS: f64 = 1.0;
/// The lowest ceiling, in dBFS. Why: the API clamps `ceiling_db` to CEILING_MINIMUM … CEILING_MAXIMUM.
pub const CEILING_MINIMUM: f64 = -24.0;
/// The highest ceiling, in dBFS.
pub const CEILING_MAXIMUM: f64 = 0.0;
/// The sample rate of the feeds, in hertz.
const RATE: u32 = 48000;
/// The input selector of the M475A: what it hears (a Tap bus, through its monitor), with its label.
///
/// Why: the API accepts only these buses, and the face shows these labels.
pub const SOURCES: [(&str, &str); 5] = [
    ("wbs_hw2", "Cue/HP"),
    ("wbs_hw1", "Speakers"),
    ("wbs_input_bus", "To Tap"),
    ("wbs_meter_tap", "Meter"),
    ("wbs_test_point", "Test point"),
];

/// The drop of DIM at the start, in decibels. Each M475A has its own depth (`Settings::dim_decibels`, XTM (Ward-Beck XTM console) issue 437).
pub const DIM_DECIBELS: f64 = -20.0;
/// The deepest DIM, in decibels. Why: the API takes `dim_db` only from DIM_MINIMUM to DIM_MAXIMUM.
pub const DIM_MINIMUM: f64 = -30.0;
/// The shallowest DIM, in decibels. Why: DIM never makes an M475A louder, and less than 10 decibels is not a dim.
pub const DIM_MAXIMUM: f64 = -10.0;

/// The settings of one M475A.
///
/// Why: the Cue/HP M475A and each output's M475A use the same settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The HP knob, 0 … 1 (taper: 0 = off, 1 = 0 decibels).
    pub level: f64,
    /// The peak that the limiter never lets pass, dBFS (`CEILING_MINIMUM` … `CEILING_MAXIMUM`).
    pub ceiling_decibels: f64,
    /// The feed starts by itself when headphones connect.
    pub follow: bool,
    /// The selected bus (one of SOURCES).
    pub source: String,
    /// MUTE: silence.
    pub mute: bool,
    /// MONO: left + right on both sides.
    pub mono: bool,
    /// DIM: the level is `dim_decibels` down (user, 2026-12-08: "there should be a DIM button").
    pub dim: bool,
    /// The depth of DIM, in decibels (`DIM_MINIMUM` … `DIM_MAXIMUM`; DIM_DECIBELS at the start). Each M475A has its own.
    pub dim_decibels: f64,
    /// Each feed fades up from SAFE_DECIBELS. The Cue/HP settings keep it, and it applies to each M475A.
    pub soft_start: bool,
    /// SOLO IN: the module follows the console's PFL (pre-fader listen) and AFL (after-fader listen) inputs. None: nobody
    /// pressed the key, and `follows_the_console` gives the answer.
    pub solo_in: Option<bool>,
}

/// The first settings: knob at 0.5, ceiling −12 dBFS, follow on, Cue/HP, soft start on. Why: a safe start.
impl Default for Settings {
    fn default() -> Self {
        Settings { level: 0.5, ceiling_decibels: -12.0, follow: true, source: SOURCES[0].0.into(), mute: false, mono: false, dim: false, dim_decibels: DIM_DECIBELS, soft_start: true, solo_in: None }
    }
}

/// Gives the gain of the knob in decibels: 60 decibels of travel, 0 at full. The bottom is off (None).
///
/// Why: the feeds and the output volume use the same taper.
pub fn knob_decibels(level: f64) -> Option<f64> {
    let clamped = level.clamp(0.0, 1.0);
    (clamped > 0.001).then_some((clamped - 1.0) * 60.0)
}

/// Tells if the M475A takes the console's PFL (pre-fader listen) and AFL (after-fader listen) in front of its source
/// `source`: what its SOLO IN key says; until it is pressed, the Cue/HP M475A does, and an output's M475A does when it
/// monitors a mix (the Speakers or the Cue/HP bus, not a meter, a test point or the way into the Tap).
///
/// Why: the feed, the SOLO IN key of the face and GET /api/headphones must agree.
fn follows_the_console(is_cue: bool, settings: &Settings) -> bool {
    settings.solo_in.unwrap_or(is_cue || settings.source == "wbs_hw1" || settings.source == "wbs_hw2")
}

/// The settings of one hardware output's M475A: the same controls as Cue/HP. `source` "" = off (it feeds nothing).
///
/// Why: each output also remembers which plain link it took over.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputSettings {
    /// The controls.
    pub settings: Settings,
    /// The bus whose plain hardware output link to this output the M475A took over ("" = none). The M475A carries that bus
    /// now (with its knob and limiter). It gives the link back when it lets go.
    pub replaced: String,
    /// The operator set the level or DIM here, so the Tap keeps the output at it. Else the computer's volume stays.
    pub holds_level: bool,
    /// The operator muted or unmuted here.
    pub holds_mute: bool,
}

/// An output's M475A starts off (no source). Why: it plays nothing until the user pushes a key.
impl Default for OutputSettings {
    fn default() -> Self {
        OutputSettings { settings: Settings { source: String::new(), ..Settings::default() }, replaced: String::new(), holds_level: false, holds_mute: false }
    }
}

/// Applies a POST body to the settings of one M475A. A bad value changes nothing and gives an error.
///
/// `may_be_off`: a hardware output's M475A can select no input ("" or null). The Cue/HP M475A always listens to a bus.
///
/// Why: the Cue/HP and the output POSTs use the same checks.
pub fn apply(settings: &mut Settings, data: &serde_json::Map<String, Value>, may_be_off: bool) -> Result<(), String> {
    let mut updated = settings.clone();
    if let Some(value) = data.get("level") {
        updated.level = value.as_f64().filter(|number| number.is_finite()).ok_or("level must be 0 to 1")?.clamp(0.0, 1.0);
    }
    if let Some(value) = data.get("ceiling_db") {
        updated.ceiling_decibels = value.as_f64().filter(|number| number.is_finite()).ok_or("ceiling_db must be a number")?.clamp(CEILING_MINIMUM, CEILING_MAXIMUM);
    }
    if let Some(value) = data.get("follow") {
        updated.follow = value.as_bool().ok_or("follow must be true or false")?;
    }
    if let Some(value) = data.get("source") {
        let off = value.is_null() || value.as_str() == Some("");
        updated.source = if off && may_be_off {
            String::new()
        } else {
            value.as_str().filter(|name| SOURCES.iter().any(|(bus, _)| bus == name)).ok_or("source must be one of the TAP buses in sources")?.to_string()
        };
    }
    if let Some(value) = data.get("mute") {
        updated.mute = value.as_bool().ok_or("mute must be true or false")?;
    }
    if let Some(value) = data.get("mono") {
        updated.mono = value.as_bool().ok_or("mono must be true or false")?;
    }
    if let Some(value) = data.get("dim") {
        updated.dim = value.as_bool().ok_or("dim must be true or false")?;
    }
    if let Some(value) = data.get("dim_db") {
        // No clamp: a clamped 20 would silently become −10, the shallowest DIM.
        updated.dim_decibels = value.as_f64().filter(|number| (DIM_MINIMUM..=DIM_MAXIMUM).contains(number)).ok_or("dim_db must be -30 to -10")?;
    }
    if let Some(value) = data.get("soft_start") {
        updated.soft_start = value.as_bool().ok_or("soft_start must be true or false")?;
    }
    if let Some(value) = data.get("solo_in") {
        updated.solo_in = Some(value.as_bool().ok_or("solo_in must be true or false")?);
    }
    *settings = updated;
    Ok(())
}

/// Gives the feeds to stop and the feeds to start. `running` and `wanted` are (feed key, bus).
///
/// Why: the watcher matches the feeds to the headphones and outputs. A feed whose bus changed stops and starts again,
/// so it is safe again (from SAFE_DECIBELS).
pub fn plan(running: &[(String, String)], wanted: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let stop: Vec<String> = running.iter().filter(|feed| !wanted.contains(feed)).map(|(key, _)| key.clone()).collect();
    let start: Vec<String> = wanted
        .iter()
        .filter(|wanted_feed| !running.iter().any(|feed| feed.0 == wanted_feed.0 && !stop.contains(&feed.0)))
        .map(|(key, _)| key.clone())
        .collect();
    (stop, start)
}

// ---------------------------------------------------------------------------
// The state
// ---------------------------------------------------------------------------

/// The M475A of a feed: the Cue/HP M475A (one feed for each pair of headphones) or a hardware output's own M475A.
///
/// Why: a feed reads its settings from its M475A on each block.
#[derive(Clone, Debug, PartialEq)]
enum Unit {
    CueHeadphones,
    Output(String),
}

/// One running feed: its label, its stop flag, its start time and its bus.
struct Feed {
    label: String,
    stop: Arc<AtomicBool>,
    since: Instant,
    /// The bus that it listens to. A new selection starts the feed again, safe again.
    source: String,
}

/// The state of the module: the settings, the outputs, the headphones, the feeds and the peaks.
struct State {
    settings: Settings,
    /// The M475A of each hardware output, by sink name (kept while the output is away).
    outputs: BTreeMap<String, OutputSettings>,
    /// The hardware outputs on the host now.
    present: Vec<HardwareOutput>,
    connected: Vec<Phones>,
    /// The feeds by key: "hp:<sink>" (Cue/HP to a pair of headphones) or "out:<sink>" (an output's M475A).
    feeds: HashMap<String, Feed>,
    /// The loudest sample sent in the last second (dBFS): Cue/HP, and each output.
    peak_decibels: f64,
    output_peak_decibels: HashMap<String, f64>,
    /// What the source of each feed carries, on each channel (dBFS, peak of 1 second): 6 channels for the Tap's 5.1 points.
    source_decibels: Vec<f64>,
    output_source_decibels: HashMap<String, Vec<f64>>,
    /// The listen bus that each feed plays now, by feed key: "pfl" or "afl". A feed on its programme is not here.
    listening: HashMap<String, String>,
    /// The plain hardware output links (bus, sink), as `raw_links` last read them. The watcher reads them again every 5
    /// seconds, and after each change it makes. Why: GET /api/headphones reads this copy, not pactl (#79: 25 milliseconds
    /// to < 1 millisecond).
    links: Vec<(String, String)>,
}

/// The one state, made at the first call of `state`.
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

impl State {
    /// Makes a state with no outputs, headphones or feeds yet.
    fn new(settings: Settings, outputs: BTreeMap<String, OutputSettings>) -> State {
        State { settings, outputs, present: Vec::new(), connected: Vec::new(), feeds: HashMap::new(), peak_decibels: -120.0, output_peak_decibels: HashMap::new(), source_decibels: Vec::new(), output_source_decibels: HashMap::new(), listening: HashMap::new(), links: Vec::new() }
    }
}

/// Gives the locked state. At the first call, it loads headphones.json.
///
/// Why: the API, the watcher and the feed threads share it.
fn state() -> MutexGuard<'static, State> {
    STATE.get_or_init(|| {
        let (settings, outputs) = load();
        Mutex::new(State::new(settings, outputs))
    })
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the devices of the module (GET /api/plugins): the Cue/HP M475A (it feeds each pair of headphones), then
/// the M475A of each hardware output.
///
/// Why: the Tap lists each module's devices. The call is fast: it reads the state under its lock (no pactl). Before
/// the watcher starts, it gives only Cue/HP, idle.
pub fn devices() -> Vec<wbs_plugin::Device> {
    match STATE.get() {
        Some(shared) => devices_of(&shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())),
        None => devices_of(&State::new(Settings::default(), BTreeMap::new())),
    }
}

/// Gives the devices of a state. Why: `devices` and the tests use it.
fn devices_of(state: &State) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    let mut listed = vec![Device {
        id: "cue-hp".into(),
        label: "M475A CUE/HP".into(),
        kind: "monitor".into(),
        on: state.feeds.keys().any(|key| key.starts_with("hp:")),
        reads: vec![state.settings.source.clone()],
        endpoints: vec!["/api/headphones".into()],
        extra: json!({"level": state.settings.level, "ceiling_db": state.settings.ceiling_decibels, "mute": state.settings.mute,
            "headphones": state.connected.iter().map(|phones| json!({"sink": phones.sink, "label": phones.label, "kind": phones.kind})).collect::<Vec<_>>()}),
        ..Default::default()
    }];
    let default_output = OutputSettings::default();
    listed.extend(state.present.iter().map(|output| {
        let settings = &state.outputs.get(&output.sink).unwrap_or(&default_output).settings;
        Device {
            id: format!("m475a:{}", output.sink),
            label: format!("M475A {}", output.label),
            kind: "monitor".into(),
            on: state.feeds.contains_key(&format!("out:{}", output.sink)),
            reads: (!settings.source.is_empty()).then(|| settings.source.clone()).into_iter().collect(),
            endpoints: vec![format!("/api/headphones#{}", output.sink)],
            extra: json!({"sink": output.sink, "card": output.card, "card_name": output.card_name, "level": settings.level, "mute": settings.mute}),
            ..Default::default()
        }
    }));
    listed
}

/// Gives the GET /api/headphones reply: the Cue/HP settings, the headphones, the outputs and the levels.
///
/// Why: the face polls it, and the parameters read it. It reads only the state under its lock (no pactl), so it
/// answers in less than 1 millisecond.
pub fn status() -> Value {
    status_of(&state())
}

/// Gives the status of a state. Why: `status` and the tests use it.
fn status_of(state: &State) -> Value {
    let links = &state.links;
    let soft = state.settings.soft_start;
    let ramping = |feed: Option<&Feed>| soft && feed.map(|feed| feed.since.elapsed().as_secs_f64() < RAMP_SECONDS).unwrap_or(false);
    let phones: Vec<Value> = state
        .connected
        .iter()
        .map(|phones| {
            let feed = state.feeds.get(&format!("hp:{}", phones.sink));
            json!({"sink": phones.sink, "label": phones.label, "kind": phones.kind, "feeding": feed.is_some(), "ramping": ramping(feed)})
        })
        .collect();
    let outputs: Vec<Value> = state
        .present
        .iter()
        .map(|output| {
            let default_output = OutputSettings::default();
            let output_settings = state.outputs.get(&output.sink).unwrap_or(&default_output);
            let feed = state.feeds.get(&format!("out:{}", output.sink));
            // What reaches it: the input of its M475A and each plain hardware output link from a Tap bus.
            let mut hears: Vec<&str> = links.iter().filter(|(_, linked_sink)| linked_sink == &output.sink).map(|(bus, _)| bus.as_str()).collect();
            if !output_settings.settings.source.is_empty() && !hears.contains(&output_settings.settings.source.as_str()) {
                hears.push(&output_settings.settings.source);
            }
            // What the output is at: the operator's setting where there is one, else what the computer has.
            let level = if output_settings.holds_level { output_settings.settings.level } else { output.system_level.unwrap_or(output_settings.settings.level) };
            let mute = if output_settings.holds_mute { output_settings.settings.mute } else { output_settings.settings.mute || output.system_mute };
            json!({
                "sink": output.sink, "label": output.label, "card": output.card, "card_name": output.card_name,
                "level": level, "ceiling_db": output_settings.settings.ceiling_decibels, "source": output_settings.settings.source, "listen": state.listening.get(&format!("out:{}", output.sink)), "solo_in": follows_the_console(false, &output_settings.settings),
                "mute": mute, "mono": output_settings.settings.mono, "dim": output_settings.settings.dim, "dim_db": output_settings.settings.dim_decibels, "hears": hears,
                "feeding": feed.is_some(), "ramping": ramping(feed),
                "peak_db": (state.output_peak_decibels.get(&output.sink).copied().unwrap_or(-120.0) * 10.0).round() / 10.0,
                "source_db": state.output_source_decibels.get(&output.sink).cloned().unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "level": state.settings.level, "ceiling_db": state.settings.ceiling_decibels, "follow": state.settings.follow,
        "source": state.settings.source, "listen": state.listening.iter().find(|(key, _)| key.starts_with("hp:")).map(|(_, bus)| bus), "mute": state.settings.mute, "mono": state.settings.mono, "dim": state.settings.dim, "soft_start": state.settings.soft_start, "solo_in": follows_the_console(true, &state.settings),
        "dim_db": state.settings.dim_decibels, "dim_range": [DIM_MINIMUM, DIM_MAXIMUM],
        "sources": SOURCES.iter().map(|(bus, label)| json!({"bus": bus, "label": label})).collect::<Vec<_>>(),
        "safe_db": SAFE_DECIBELS, "ramp_s": RAMP_SECONDS, "ceiling_range": [CEILING_MINIMUM, CEILING_MAXIMUM],
        "headphones": phones, "peak_db": (state.peak_decibels * 10.0).round() / 10.0, "source_db": state.source_decibels,
        "outputs": outputs,
    })
}

/// Applies a POST /api/headphones. Without "sink": the Cue/HP M475A. With "sink": that hardware output's M475A.
///
/// Why: the face and the parameters set the M475As through it. It matches the feeds at once and gives the status.
pub fn set(data: &serde_json::Map<String, Value>) -> Result<Value, String> {
    match data.get("sink") {
        None | Some(Value::Null) => {
            let mut guard = state();
            let mut settings = guard.settings.clone();
            apply(&mut settings, data, false)?;
            guard.settings = settings;
            save(&guard);
        }
        Some(value) => {
            let sink = value.as_str().filter(|name| !name.is_empty()).ok_or("sink must be a hardware output name")?;
            set_output(sink, data)?;
        }
    }
    reconcile();
    Ok(status())
}

/// Takes a POST's level, DIM and MUTE into what the Tap keeps the output at. DIM on an output whose level nobody set
/// starts from the computer's volume, so that it only ever goes down from there.
///
/// Why: only what the operator touched goes to the output.
fn hold(output: &mut OutputSettings, data: &serde_json::Map<String, Value>, system_level: Option<f64>) {
    if data.contains_key("dim") && !output.holds_level {
        output.settings.level = system_level.unwrap_or(output.settings.level);
    }
    if data.contains_key("level") || data.contains_key("dim") {
        output.holds_level = true;
    }
    if data.contains_key("mute") {
        output.holds_mute = true;
    }
}

/// Applies a POST to one output's M475A. It gives back and takes over plain links, and sets the output volume.
///
/// Why: a new input must not double a plain link that already feeds the output.
fn set_output(sink: &str, data: &serde_json::Map<String, Value>) -> Result<(), String> {
    let (before, mut after, system_level) = {
        let guard = state();
        if !guard.present.iter().any(|output| output.sink == sink) && !guard.outputs.contains_key(sink) {
            return Err(format!("no hardware output {sink}"));
        }
        let output = guard.outputs.get(sink).cloned().unwrap_or_default();
        let system_level = guard.present.iter().find(|present| present.sink == sink).and_then(|present| present.system_level);
        (output.clone(), output, system_level)
    };
    apply(&mut after.settings, data, true)?;
    let (old, new) = (before.settings.source.clone(), after.settings.source.clone());
    if old != new {
        // Give back the plain link that it took over, then take over the link of the new bus (no double feed).
        if !after.replaced.is_empty() && after.replaced != new {
            if let Err(error) = services::hardware().set(&format!("{}.monitor", after.replaced), sink, true) {
                wbs_log::warn("headphones", &format!("{sink}: give back {}: {error}", after.replaced));
            }
            after.replaced.clear();
        }
        if !new.is_empty() && raw_links().iter().any(|(bus, linked_sink)| bus == &new && linked_sink == sink) {
            match services::hardware().set(&format!("{new}.monitor"), sink, false) {
                Ok(_) => after.replaced = new.clone(),
                Err(error) => wbs_log::warn("headphones", &format!("{sink}: take over {new}: {error}")),
            }
        }
        wbs_log::information("headphones", &format!("{sink}: M475A input {} -> {}", if old.is_empty() { "off" } else { &old }, if new.is_empty() { "off" } else { &new }));
    }
    // The level, DIM and MUTE are the output's own volume (user, 2026-12-09: "the wheel does not adjust the volume":
    // Chrome and each other player sent straight to the output, not through the M475A's feed). Each sound on the
    // output follows.
    if ["level", "dim", "mute"].iter().any(|key| data.contains_key(*key)) {
        hold(&mut after, data, system_level);
    }
    // A DIM or a DIM DEPTH change glides (no click, XTM issue 437); the wheel goes at once, as before. Only what the
    // operator holds goes out (output_volume::wish_of): a module that nobody set changes nothing on the computer.
    let dim_moved = before.settings.dim != after.settings.dim || before.settings.dim_decibels != after.settings.dim_decibels;
    if before.settings.level != after.settings.level || dim_moved || before.settings.mute != after.settings.mute || before.holds_level != after.holds_level || before.holds_mute != after.holds_mute {
        let wheel_moved = data.contains_key("level") && before.settings.level != after.settings.level;
        output_volume::set(sink, output_volume::wish_of(&after, dim_moved && !wheel_moved, system_level.and_then(knob_decibels)));
    }
    let mut guard = state();
    guard.outputs.insert(sink.to_string(), after);
    save(&guard);
    drop(guard);
    if old != new {
        refresh_links();
    }
    Ok(())
}

/// Reads the plain hardware output links again (one pactl call) and keeps them in the state.
///
/// Why: the status reads the kept copy. The watcher calls this every 5 seconds, and the API after it changes a link.
pub(crate) fn refresh_links() {
    let links = raw_links();
    state().links = links;
}

/// Tells if an output's M475A listens to `bus`.
///
/// Why: the patchbay asks it (through services::Headphones), for example to show that hardware output 1 is already on the speakers.
pub fn feeds_from(bus: &str) -> bool {
    state().outputs.values().any(|output| output.settings.source == bus)
}

// ---------------------------------------------------------------------------
// The watcher and the feeds
// ---------------------------------------------------------------------------

/// The longest time between two looks at the outputs. Why: a missed event (or no `pactl subscribe`) is caught then.
const LOOK_EVERY: Duration = Duration::from_secs(5);

/// Tells if a line of `pactl subscribe` is about an output: a sink, a card or the server (the default sink).
/// Why: the streams of the feeds themselves ("sink-input") must not wake the watcher.
fn about_outputs(line: &str) -> bool {
    line.contains(" on sink #") || line.contains(" on card #") || line.contains(" on server")
}

/// Starts the watcher: it looks for headphones and hardware outputs, and starts and stops the feeds to match, when
/// the sound server says that a sink, a card or the server changed (`pactl subscribe`), and at least every 5 seconds.
///
/// Why: the plugin's `start` calls it. Headphones and sound cards come and go at any time. It polled
/// `pactl -f json list sinks` every 0.5 seconds, a process and a sound server request twice a second on an idle Tap
/// (Ward-Beck-Audio-Tap#38); now a plug is seen at once, and nothing runs while nothing changes.
pub fn start() {
    let bell: Arc<(Mutex<bool>, std::sync::Condvar)> = Arc::default();
    let ringer = bell.clone();
    thread::Builder::new()
        .name("headphones-ear".into())
        .spawn(move || loop {
            let mut command = std::process::Command::new("pactl");
            command.arg("subscribe").env("LC_ALL", "C").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
            // It holds a client of the sound server: it must not run on after the Tap.
            wbs_sys::die_with_parent(&mut command);
            let child = command.spawn();
            if let Ok(mut subscriber) = child {
                if let Some(output_stream) = subscriber.stdout.take() {
                    use std::io::BufRead;
                    for line in std::io::BufReader::new(output_stream).lines().map_while(Result::ok) {
                        if about_outputs(&line) {
                            *ringer.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
                            ringer.1.notify_one();
                        }
                    }
                }
                let _ = subscriber.kill();
                let _ = subscriber.wait();
            }
            // No pactl, or the sound server went away: try again later (the 5-second look still runs).
            thread::sleep(Duration::from_secs(2));
        })
        .ok();
    thread::Builder::new()
        .name("headphones".into())
        .spawn(move || loop {
            reconcile();
            let (rang_flag, condition) = &*bell;
            let guard = rang_flag.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let (mut guard, _) = condition.wait_timeout_while(guard, LOOK_EVERY, |rang| !*rang).unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = false;
            drop(guard);
            // A plug gives a few events at once: one look after them.
            thread::sleep(Duration::from_millis(100));
            *rang_flag.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = false;
        })
        .ok();
}
#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(devices_of(&state).iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["cue-hp"]);
        state.present.push(HardwareOutput { sink: "alsa_output.usb".into(), label: "USB Audio".into(), card: "1".into(), card_name: "USB".into(), ..Default::default() });
        let listed = devices_of(&state);
        assert_eq!(listed.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["cue-hp", "m475a:alsa_output.usb"]);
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
}
