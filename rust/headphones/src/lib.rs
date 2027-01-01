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
//! - checks.rs: MONO, CUT L, CUT R and the polarity of the right side as one matrix, and NORMAL.
//! - room_set.rs: the setters of the control room, the HEAR pre-selects and NORMAL.
//! - tests.rs: the tests of this file.
//! - control_room.rs: loudspeakers A and B on two outputs, their trims, and what B takes from A.
//! - preselect.rs: HEAR 1 to 4, four flows ready to hear in place of the input.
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
//!   null. "solo_assign" and "solo" (beside "source", and in each output): the solo input of the module (solo.rs).
//!   "solo_in": SOLO ASSIGN is not OFF (the key of an older face).
//! - POST /api/headphones (Cue/HP): {"level": 0-1, "ceiling_db": -24…0, "follow", "source": bus, "mute", "mono",
//!   "dim", "dim_db": -30…-10, "soft_start", "solo_assign"}
//! - POST /api/headphones (an output): {"sink": "<output>", "level", "ceiling_db", "source": bus | "" (off), "mute",
//!   "mono", "dim", "dim_db", "solo_assign"}
//! - The request of a LOGIC program, in each of the two POSTs: {"solo_control", "solo_dim", "solo_mute"} (solo.rs).
//! - The checks (checks.rs), in each of the two POSTs: {"cut_left", "cut_right", "invert_right"}; GET gives them, and
//!   "checks" (one of them, or MONO, is on). POST {"normal": "cue" | "control_room" | "all"} clears MONO and the checks.
//! - The pre-selects (preselect.rs): "preselect": 0 (INPUT) … 4 in each of the two POSTs; GET gives "preselect",
//!   "hear" and "preselects": [{"flow", "label", "there"}] (always four). POST {"preselect_flow": {"number": 1-4,
//!   "flow": "<flow>" | ""}} sets the source of one HEAR key.
//! - The control room (control_room.rs): GET gives "control_room": {"set", "a", "b", "playing", "playing_now",
//!   "there", "trim_a_db", "trim_b_db", and the controls of loudspeaker A}. POST {"control_room": {"a": "<output>",
//!   "b": "<output>", "trim_a_db", "trim_b_db", "playing": "a" | "b", "level", "mute", "dim", "dim_db", "mono",
//!   "cut_left", "cut_right", "invert_right", "preselect"}}.
//!
//! The crosspoints that it takes over and gives back belong to apps/hardware, through `services::hardware()`.

mod room_set;
mod checks;
mod control_room;
mod dsp;
mod listen;
mod output_volume;
mod plugin;
mod preselect;
mod sinks;
mod solo;
mod store;
mod watch;
pub use checks::{any_check, check_matrix, normal, MatrixGlide, NORMAL_MATRIX};
pub use control_room::{effective, ControlRoom, TRIM_MAXIMUM, TRIM_MINIMUM};
pub use dsp::{ramp_decibels, GainGlide, Limiter};
pub use preselect::{FlowSource, HearMix, HearReader, PRESELECTS};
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
    /// SOLO ASSIGN: does the module obey the console's PFL (pre-fader listen) and AFL (after-fader listen) inputs, and
    /// who decides. None: nobody set it, and `solo::assign_of` gives the answer.
    pub solo_assign: Option<wbs_rackio::listen::SoloAssign>,
    /// The pre-select that it hears in place of its input: 0 = INPUT, 1 … 4 = HEAR 1 … 4 (preselect.rs).
    pub preselect: u8,
    /// CUT L: the left loudspeaker is silent. A check: never saved (checks.rs).
    pub cut_left: bool,
    /// CUT R: the right loudspeaker is silent. A check: never saved.
    pub cut_right: bool,
    /// The polarity of the right side is turned. A check: never saved.
    pub invert_right: bool,
}

/// The first settings: knob at 0.5, ceiling −12 dBFS, follow on, Cue/HP, soft start on. Why: a safe start.
impl Default for Settings {
    fn default() -> Self {
        Settings { level: 0.5, ceiling_decibels: -12.0, follow: true, source: SOURCES[0].0.into(), mute: false, mono: false, dim: false, dim_decibels: DIM_DECIBELS, soft_start: true, solo_assign: None, preselect: 0, cut_left: false, cut_right: false, invert_right: false }
    }
}

/// Gives the gain of the knob in decibels: 60 decibels of travel, 0 at full. The bottom is off (None).
///
/// Why: the feeds and the output volume use the same taper.
pub fn knob_decibels(level: f64) -> Option<f64> {
    let clamped = level.clamp(0.0, 1.0);
    (clamped > 0.001).then_some((clamped - 1.0) * 60.0)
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
    solo::apply_assign(&mut updated, data)?;
    if let Some(value) = data.get("preselect") {
        updated.preselect = preselect::parse(value)?;
    }
    apply_checks(&mut updated, data)?;
    *settings = updated;
    Ok(())
}

/// Applies the check keys of a POST body: "cut_left", "cut_right", "invert_right". Why: `apply` stays short.
fn apply_checks(updated: &mut Settings, data: &serde_json::Map<String, Value>) -> Result<(), String> {
    for (key, check) in [("cut_left", &mut updated.cut_left), ("cut_right", &mut updated.cut_right), ("invert_right", &mut updated.invert_right)] {
        if let Some(value) = data.get(key) {
            *check = value.as_bool().ok_or_else(|| format!("{key} must be true or false"))?;
        }
    }
    Ok(())
}

/// Gives the JSON (JavaScript Object Notation) of the checks and the pre-select of one M475A: the three check keys, `checks` (one of them, or
/// MONO, is on), `preselect` (0 = INPUT) and `hear` (the same as a word, for the parameters).
///
/// Why: the status of Cue/HP and of each output carry the same keys.
fn checks_json(settings: &Settings) -> Value {
    json!({"cut_left": settings.cut_left, "cut_right": settings.cut_right, "invert_right": settings.invert_right, "checks": any_check(settings),
        "preselect": settings.preselect, "hear": preselect::hear_word(settings.preselect)})
}

/// Puts each key of `extra` into the JSON object `target`. Why: the status is made of parts.
fn merge(target: &mut Value, extra: Value) {
    if let (Some(object), Value::Object(added)) = (target.as_object_mut(), extra) {
        object.extend(added);
    }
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
    /// The request of a LOGIC program for each M475A, by `solo::CUE_KEY` or the sink name. In memory only (solo.rs).
    solo_requests: HashMap<String, wbs_rackio::listen::SoloRequest>,
    /// The reader of the triggers of the console and of the ARMED programs of LOGIC.
    solo_watch: wbs_rackio::listen::SoloWatch,
    /// The plain hardware output links (bus, sink), as `raw_links` last read them. The watcher reads them again every 5
    /// seconds, and after each change it makes. Why: GET /api/headphones reads this copy, not pactl (#79: 25 milliseconds
    /// to < 1 millisecond).
    links: Vec<(String, String)>,
    /// The control room: loudspeakers A and B (control_room.rs).
    control_room: ControlRoom,
    /// The flows of HEAR 1 to 4 ("": empty), for each M475A (preselect.rs).
    preselect_flows: [String; PRESELECTS],
    /// The pre-select flows that a feed found stopped (no new sound). The status then says that they are not there.
    stopped_flows: Vec<String>,
}

/// The one state, made at the first call of `state`.
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

impl State {
    /// Makes a state with no outputs, headphones or feeds yet.
    fn new(settings: Settings, outputs: BTreeMap<String, OutputSettings>) -> State {
        State { settings, outputs, present: Vec::new(), connected: Vec::new(), feeds: HashMap::new(), peak_decibels: -120.0, output_peak_decibels: HashMap::new(), source_decibels: Vec::new(), output_source_decibels: HashMap::new(), listening: HashMap::new(), links: Vec::new(),
            control_room: ControlRoom::default(), preselect_flows: preselect::default_flows(), stopped_flows: Vec::new(),
            solo_requests: HashMap::new(), solo_watch: wbs_rackio::listen::SoloWatch::new(wbs_mxl::engine().shared_memory_base_folder()) }
    }
    /// Gives the names of the hardware outputs on the host now. Why: the control room asks which pair is there.
    fn present_sinks(&self) -> Vec<String> {
        self.present.iter().map(|output| output.sink.clone()).collect()
    }
}

/// Gives the locked state. At the first call, it loads headphones.json.
///
/// Why: the API, the watcher and the feed threads share it.
fn state() -> MutexGuard<'static, State> {
    STATE.get_or_init(|| {
        let (settings, outputs) = load();
        let mut loaded = State::new(settings, outputs);
        (loaded.control_room, loaded.preselect_flows) = store::load_room();
        Mutex::new(loaded)
    })
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Gives the devices of the module (GET /api/plugins): the Cue/HP M475A (it feeds each pair of headphones), then
/// the M475A of each hardware output, then the control room.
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
    // The control room: on while its loudspeakers are picked. It reads the input of loudspeaker A and each pre-select.
    let leader = state.outputs.get(&state.control_room.loudspeakers[0]).filter(|_| state.control_room.is_set());
    listed.push(Device {
        id: "control-room".into(),
        label: "CONTROL ROOM".into(),
        kind: "monitor".into(),
        on: state.control_room.is_set(),
        reads: leader.map(|output| output.settings.source.clone()).filter(|source| !source.is_empty()).into_iter().collect(),
        endpoints: vec!["/api/headphones#control_room".into()],
        extra: json!({"a": state.control_room.loudspeakers[0], "b": state.control_room.loudspeakers[1], "playing": control_room::PLACES[state.control_room.playing.min(1)]}),
        ..Default::default()
    });
    listed
}

/// Gives the GET /api/headphones reply: the Cue/HP settings, the headphones, the outputs and the levels.
///
/// Why: the face polls it, and the parameters read it. It reads only the state under its lock (no pactl), so it
/// answers in less than 1 millisecond.
pub fn status() -> Value {
    let mut guard = state();
    // The triggers of the console and the ARMED programs, as the files say now (solo.rs).
    guard.solo_watch.look();
    status_of(&guard)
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
            // Loudspeaker B of the control room shows what it follows: the controls of A, with its own CEILING.
            let mut output_settings = state.outputs.get(&output.sink).cloned().unwrap_or_default();
            if let Some(followed) = effective(&state.control_room, &state.outputs, &output.sink) {
                output_settings.settings = followed;
            }
            let feed = state.feeds.get(&format!("out:{}", output.sink));
            // What reaches it: the input of its M475A and each plain hardware output link from a Tap bus.
            let mut hears: Vec<&str> = links.iter().filter(|(_, linked_sink)| linked_sink == &output.sink).map(|(bus, _)| bus.as_str()).collect();
            if !output_settings.settings.source.is_empty() && !hears.contains(&output_settings.settings.source.as_str()) {
                hears.push(&output_settings.settings.source);
            }
            // What the output is at: the operator's setting where there is one, else what the computer has.
            let level = if output_settings.holds_level { output_settings.settings.level } else { output.system_level.unwrap_or(output_settings.settings.level) };
            let mute = if output_settings.holds_mute { output_settings.settings.mute } else { output_settings.settings.mute || output.system_mute };
            let mut reply = json!({
                "sink": output.sink, "label": output.label, "card": output.card, "card_name": output.card_name,
                "level": level, "ceiling_db": output_settings.settings.ceiling_decibels, "source": output_settings.settings.source, "listen": state.listening.get(&format!("out:{}", output.sink)),
                "mute": mute, "mono": output_settings.settings.mono, "dim": output_settings.settings.dim, "dim_db": output_settings.settings.dim_decibels, "hears": hears,
                "feeding": feed.is_some(), "ramping": ramping(feed),
                "peak_db": (state.output_peak_decibels.get(&output.sink).copied().unwrap_or(-120.0) * 10.0).round() / 10.0,
                "source_db": state.output_source_decibels.get(&output.sink).cloned().unwrap_or_default(),
            });
            merge(&mut reply, checks_json(&output_settings.settings));
            merge(&mut reply, solo_json(state, false, &output.sink, &output_settings.settings, state.listening.get(&format!("out:{}", output.sink))));
            reply["control_room"] = json!(state.control_room.place_of(&output.sink).map(|place| control_room::PLACES[place]));
            reply
        })
        .collect();
    let mut reply = json!({
        "level": state.settings.level, "ceiling_db": state.settings.ceiling_decibels, "follow": state.settings.follow,
        "source": state.settings.source, "listen": state.listening.iter().find(|(key, _)| key.starts_with("hp:")).map(|(_, bus)| bus), "mute": state.settings.mute, "mono": state.settings.mono, "dim": state.settings.dim, "soft_start": state.settings.soft_start,
        "dim_db": state.settings.dim_decibels, "dim_range": [DIM_MINIMUM, DIM_MAXIMUM],
        "sources": SOURCES.iter().map(|(bus, label)| json!({"bus": bus, "label": label})).collect::<Vec<_>>(),
        "safe_db": SAFE_DECIBELS, "ramp_s": RAMP_SECONDS, "ceiling_range": [CEILING_MINIMUM, CEILING_MAXIMUM],
        "headphones": phones, "peak_db": (state.peak_decibels * 10.0).round() / 10.0, "source_db": state.source_decibels,
        "outputs": outputs,
    });
    merge(&mut reply, checks_json(&state.settings));
    merge(&mut reply, solo_json(state, true, solo::CUE_KEY, &state.settings, state.listening.iter().find(|(key, _)| key.starts_with("hp:")).map(|(_, bus)| bus)));
    reply["preselects"] = preselect::status(&state.preselect_flows, &state.stopped_flows);
    reply["control_room"] = control_room::status(&state.control_room, &state.outputs, &state.present_sinks());
    reply
}

/// Gives the solo keys of GET /api/headphones for one M475A: "solo_assign", "solo" and "solo_in" (SOLO ASSIGN is not OFF:
/// the key of an older face). `key`: `solo::CUE_KEY` or the sink name. `heard`: the bus that its feed plays now.
fn solo_json(state: &State, is_cue: bool, key: &str, settings: &Settings, heard: Option<&String>) -> Value {
    let assign = solo::assign_of(is_cue, settings);
    json!({
        "solo_assign": assign.name(),
        "solo_in": assign != wbs_rackio::listen::SoloAssign::Off,
        "solo": solo::status(&state.solo_watch, assign, state.solo_requests.get(key), heard),
    })
}

/// Applies a POST /api/headphones. Without "sink": the Cue/HP M475A. With "sink": that hardware output's M475A.
///
/// Why: the face and the parameters set the M475As through it. It matches the feeds at once and gives the status.
pub fn set(data: &serde_json::Map<String, Value>) -> Result<Value, String> {
    if let Some(value) = data.get("normal") {
        room_set::set_normal(value)?;
        return Ok(status());
    }
    if let Some(value) = data.get("preselect_flow") {
        room_set::set_preselect_flow(value)?;
        return Ok(status());
    }
    if let Some(value) = data.get("control_room") {
        room_set::set_control_room(value)?;
        reconcile();
        return Ok(status());
    }
    if data.contains_key("solo_control") {
        let request = solo::request_from(data, &wbs_plugin::rewindle::client().name)?;
        state().solo_requests.insert(solo::key_from(data)?, request);
        return Ok(status());
    }
    match data.get("sink") {
        None | Some(Value::Null) => {
            let mut guard = state();
            let mut settings = guard.settings.clone();
            apply(&mut settings, data, false)?;
            if let Some(words) = preselect::refusal(&settings, &guard.preselect_flows) {
                return Err(words);
            }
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

/// Takes an output into the control room: from now on the Tap holds its volume and its mute. Where the operator had
/// not set them, they start from what the computer has, so that nothing gets louder and nothing unmutes.
///
/// Why: a pair of the control room is muted while the other pair plays; that is the operator's own choice.
fn hold_for_room(output: &mut OutputSettings, system: Option<&HardwareOutput>) {
    if !output.holds_level {
        output.settings.level = system.and_then(|present| present.system_level).unwrap_or(output.settings.level);
        output.holds_level = true;
    }
    if !output.holds_mute {
        output.settings.mute = output.settings.mute || system.is_some_and(|present| present.system_mute);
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
        // Loudspeaker B of the control room follows A: only its own CEILING is set here.
        if guard.control_room.place_of(sink) == Some(1) && data.keys().any(|key| key != "sink" && key != "ceiling_db") {
            return Err("this output is loudspeaker B of the control room: it follows A; only its ceiling_db is its own".into());
        }
        let output = guard.outputs.get(sink).cloned().unwrap_or_default();
        let system_level = guard.present.iter().find(|present| present.sink == sink).and_then(|present| present.system_level);
        (output.clone(), output, system_level)
    };
    apply(&mut after.settings, data, true)?;
    if let Some(words) = preselect::refusal(&after.settings, &state().preselect_flows) {
        return Err(words);
    }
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
    let volume_moved = before.settings.level != after.settings.level || dim_moved || before.settings.mute != after.settings.mute || before.holds_level != after.holds_level || before.holds_mute != after.holds_mute;
    let glide = dim_moved && !(data.contains_key("level") && before.settings.level != after.settings.level);
    let mut guard = state();
    guard.outputs.insert(sink.to_string(), after);
    save(&guard);
    // Loudspeaker A of the control room: B follows its level, DIM and MUTE.
    let follower = (guard.control_room.place_of(sink) == Some(0)).then(|| guard.control_room.loudspeakers[1].clone()).filter(|name| !name.is_empty());
    drop(guard);
    if volume_moved {
        apply_volume(sink, glide);
        if let Some(follower) = follower {
            apply_volume(&follower, glide);
        }
    }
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
    let guard = state();
    guard.outputs.keys().any(|sink| effective(&guard.control_room, &guard.outputs, sink).is_some_and(|settings| settings.source == bus))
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
/// Asks output_volume.rs for the volume that the output `sink` must have now: its M475A, or its place in the control
/// room (control_room::wish).
///
/// Why: each change of a level, DIM, MUTE, a trim or the playing pair ends here, and here only.
pub(crate) fn apply_volume(sink: &str, glide: bool) {
    let wish = {
        let guard = state();
        // The computer's volume: the first DIM of an output that the Tap never set glides from there.
        let start = guard.present.iter().find(|present| present.sink == sink).and_then(|present| present.system_level).and_then(knob_decibels);
        control_room::wish(&guard.control_room, &guard.outputs, &guard.present_sinks(), sink, glide).map(|wish| output_volume::Wish { start, ..wish })
    };
    if let Some(wish) = wish {
        output_volume::set(sink, wish);
    }
}

/// What a feed needs for one block: the settings that count for it, the soft start, whether it may sound (the other
/// pair of the control room plays: no), and the pre-select flow that it hears in place of its input.
pub(crate) struct FeedView {
    pub settings: Settings,
    pub soft: bool,
    pub open: bool,
    pub hear: Option<String>,
    /// What the module does for the solo inputs now (solo.rs).
    pub solo: wbs_rackio::listen::SoloNow,
}

/// Gives the view of the feed of `unit`, or None when its M475A is gone (the feed then ends).
///
/// Why: a feed reads its M475A on each block; loudspeaker B reads the controls of A (control_room::effective).
pub(crate) fn feed_view(unit: &Unit) -> Option<FeedView> {
    let mut guard = state();
    let (settings, open) = match unit {
        Unit::CueHeadphones => (guard.settings.clone(), true),
        Unit::Output(sink) => (effective(&guard.control_room, &guard.outputs, sink)?, guard.control_room.feed_open(sink, &guard.present_sinks())),
    };
    let hear = preselect::heard(&settings, &guard.preselect_flows).map(String::from);
    let (is_cue, key) = match unit {
        Unit::CueHeadphones => (true, solo::CUE_KEY),
        Unit::Output(sink) => (false, sink.as_str()),
    };
    guard.solo_watch.look();
    let solo = guard.solo_watch.now(solo::assign_of(is_cue, &settings), guard.solo_requests.get(key));
    Some(FeedView { soft: guard.settings.soft_start, open, hear, settings, solo })
}

/// Keeps whether a feed found its pre-select flow stopped. Why: the status says that the flow is not there.
pub(crate) fn report_flow(flow: &str, stopped: bool) {
    let mut guard = state();
    guard.stopped_flows.retain(|listed| listed != flow);
    if stopped {
        guard.stopped_flows.push(flow.to_string());
    }
}

#[cfg(test)]
mod tests;
