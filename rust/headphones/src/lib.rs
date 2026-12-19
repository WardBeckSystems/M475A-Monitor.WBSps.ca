// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The M475A monitors: headphones on Cue/HP (HW 2), and one M475A for each other hardware output. The listener's
//! ears are protected.
//!
//! Why: the user must listen safely on headphones and on each output of the machine (user, 2026-12-01: each output
//! is protected by its M475A). The Settings check box MONITOR OVERLOAD PROTECTION (`soft_start`) is the soft start.
//!
//! Cue/HP: the Tap feeds each connected pair of headphones from the Cue/HP bus (`wbs_hw2.monitor`). Headphones are
//! Bluetooth headphones (`bluez_output.*`) and the wired jack (an ALSA card whose active port is its headphones port,
//! counted only while the jack is plugged in). Each feed:
//! - follows the headphones: it starts when they connect and stops when they go.
//! - starts safe: from SAFE_DB, it fades up to the HP knob in RAMP_S seconds. It does this each time, and again when
//!   its source comes back after QUIET_S of silence (a browser tab closed and opened again). This is the soft start.
//!   It is on until the user clears it, and it applies to each M475A.
//! - is pinned to its headphones (`node.dont-reconnect`): when they go, the feed stops. It never moves to the
//!   speakers. With no headphones, Cue/HP is silent.
//! - is limited: the gain of the HP knob, then a peak limiter at the ceiling (the user sets it, −12 dBFS at the
//!   start), then a hard clamp at the ceiling. Nothing louder reaches the ears.
//!
//! The panel is the M475A stereo monitor module: an input selector (five interlocked keys), the level knob, MUTE and
//! MONO.
//!
//! Each other hardware output of the host (each sound card sink, also the hot-plugged ones) gets its own M475A
//! (`outputs`): the same input selector, knob, MUTE, MONO and CEILING. It feeds that output through the same fade-in
//! and limiter. Its input starts off: it plays nothing until the user pushes a key. When the selected bus already
//! reaches the output through a plain HW OUT link, the M475A takes that link over (no double feed). It gives the link
//! back when it lets go. The settings are kept for each sink, so an output that comes back finds its M475A as before.
//!
//! This file holds the settings, the state, the API and the start. Other files:
//! - sinks.rs: the headphones and the hardware outputs among the host's sinks, and their volume.
//! - dsp.rs: the fade-in and the peak limiter.
//! - watch.rs: the watcher and the feed threads.
//! - store.rs: the settings in headphones.json.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/headphones: {"level", "ceiling_db", "follow", "source", "mute", "mono", "sources", "headphones",
//!   "peak_db", "outputs": [{"sink", "label", "card", "card_name", "level", "ceiling_db", "source", "mute", "mono",
//!   "hears", "feeding", "ramping", "peak_db"}]}
//! - POST /api/headphones (Cue/HP): {"level": 0-1, "ceiling_db": -24…0, "follow", "source": bus, "mute", "mono",
//!   "dim", "soft_start"}
//! - POST /api/headphones (an output): {"sink": "<output>", "level", "ceiling_db", "source": bus | "" (off), "mute",
//!   "mono", "dim"}
//!
//! The crosspoints that it takes over and gives back belong to apps/hardware, through `services::hardware()`.

mod dsp;
mod plugin;
mod sinks;
mod store;
mod watch;
pub use dsp::{ramp_db, Limiter};
pub use plugin::plug;
pub use sinks::{find, outputs_of, sink_vol_arg, HwOut, Phones};
pub use store::parse_saved;

use serde_json::{json, Value};
use sinks::{raw_links, sink_volume};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use store::{load, save};
use watch::reconcile;

use wbs_plugin::services;

/// The level where a feed starts, in dB, before it fades up to the knob. Why: the soft start protects the ears.
pub const SAFE_DB: f64 = -40.0;
/// The time of the fade-in, in seconds.
pub const RAMP_S: f64 = 3.0;
/// The level of silence: each sample under −80 dBFS.
///
/// Why: when the source comes back after QUIET_S of silence, the feed starts soft again.
pub const QUIET: f32 = 1e-4;
/// The time of silence after which the feed starts soft again, in seconds.
pub const QUIET_S: f64 = 1.0;
/// The lowest ceiling, in dBFS. Why: the API clamps ceiling_db to CEILING_MIN … CEILING_MAX.
pub const CEILING_MIN: f64 = -24.0;
/// The highest ceiling, in dBFS.
pub const CEILING_MAX: f64 = 0.0;
/// The sample rate of the feeds, in Hz.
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

/// The drop of DIM, in dB.
pub const DIM_DB: f64 = -20.0;

/// The settings of one M475A.
///
/// Why: the Cue/HP M475A and each output's M475A use the same settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The HP knob, 0 … 1 (taper: 0 = off, 1 = 0 dB).
    pub level: f64,
    /// The peak that the limiter never lets pass, dBFS (`CEILING_MIN` … `CEILING_MAX`).
    pub ceiling_db: f64,
    /// The feed starts by itself when headphones connect.
    pub follow: bool,
    /// The selected bus (one of SOURCES).
    pub source: String,
    /// MUTE: silence.
    pub mute: bool,
    /// MONO: left + right on both sides.
    pub mono: bool,
    /// DIM: the level is DIM_DB down (user, 2026-12-08: "there should be a DIM button").
    pub dim: bool,
    /// Each feed fades up from SAFE_DB. The Cue/HP settings keep it, and it applies to each M475A.
    pub soft_start: bool,
}

/// The first settings: knob at 0.5, ceiling −12 dBFS, follow on, Cue/HP, soft start on. Why: a safe start.
impl Default for Settings {
    fn default() -> Self {
        Settings { level: 0.5, ceiling_db: -12.0, follow: true, source: SOURCES[0].0.into(), mute: false, mono: false, dim: false, soft_start: true }
    }
}

/// Gives the gain of the knob in dB: 60 dB of travel, 0 at full. The bottom is off (None).
///
/// Why: the feeds and the output volume use the same taper.
pub fn knob_db(level: f64) -> Option<f64> {
    let l = level.clamp(0.0, 1.0);
    (l > 0.001).then_some((l - 1.0) * 60.0)
}

/// The settings of one hardware output's M475A: the same controls as Cue/HP. `source` "" = off (it feeds nothing).
///
/// Why: each output also remembers which plain link it took over.
#[derive(Clone, Debug, PartialEq)]
pub struct OutSettings {
    /// The controls.
    pub settings: Settings,
    /// The bus whose plain HW OUT link to this output the M475A took over ("" = none). The M475A carries that bus
    /// now (with its knob and limiter). It gives the link back when it lets go.
    pub replaced: String,
}

/// An output's M475A starts off (no source). Why: it plays nothing until the user pushes a key.
impl Default for OutSettings {
    fn default() -> Self {
        OutSettings { settings: Settings { source: String::new(), ..Settings::default() }, replaced: String::new() }
    }
}

/// Applies a POST body to the settings of one M475A. A bad value changes nothing and gives an error.
///
/// `may_be_off`: a hardware output's M475A can select no input ("" or null). The Cue/HP M475A always listens to a bus.
///
/// Why: the Cue/HP and the output POSTs use the same checks.
pub fn apply(s: &mut Settings, data: &serde_json::Map<String, Value>, may_be_off: bool) -> Result<(), String> {
    let mut n = s.clone();
    if let Some(v) = data.get("level") {
        n.level = v.as_f64().filter(|x| x.is_finite()).ok_or("level must be 0 to 1")?.clamp(0.0, 1.0);
    }
    if let Some(v) = data.get("ceiling_db") {
        n.ceiling_db = v.as_f64().filter(|x| x.is_finite()).ok_or("ceiling_db must be a number")?.clamp(CEILING_MIN, CEILING_MAX);
    }
    if let Some(v) = data.get("follow") {
        n.follow = v.as_bool().ok_or("follow must be true or false")?;
    }
    if let Some(v) = data.get("source") {
        let off = v.is_null() || v.as_str() == Some("");
        n.source = if off && may_be_off {
            String::new()
        } else {
            v.as_str().filter(|s| SOURCES.iter().any(|(b, _)| b == s)).ok_or("source must be one of the TAP buses in sources")?.to_string()
        };
    }
    if let Some(v) = data.get("mute") {
        n.mute = v.as_bool().ok_or("mute must be true or false")?;
    }
    if let Some(v) = data.get("mono") {
        n.mono = v.as_bool().ok_or("mono must be true or false")?;
    }
    if let Some(v) = data.get("dim") {
        n.dim = v.as_bool().ok_or("dim must be true or false")?;
    }
    if let Some(v) = data.get("soft_start") {
        n.soft_start = v.as_bool().ok_or("soft_start must be true or false")?;
    }
    *s = n;
    Ok(())
}

/// Gives the feeds to stop and the feeds to start. `running` and `wanted` are (feed key, bus).
///
/// Why: the watcher matches the feeds to the headphones and outputs. A feed whose bus changed stops and starts again,
/// so it is safe again (from SAFE_DB).
pub fn plan(running: &[(String, String)], wanted: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let stop: Vec<String> = running.iter().filter(|r| !wanted.contains(r)).map(|(k, _)| k.clone()).collect();
    let start: Vec<String> = wanted
        .iter()
        .filter(|w| !running.iter().any(|r| r.0 == w.0 && !stop.contains(&r.0)))
        .map(|(k, _)| k.clone())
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
    Hp,
    Out(String),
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
    outputs: BTreeMap<String, OutSettings>,
    /// The hardware outputs on the host now.
    present: Vec<HwOut>,
    connected: Vec<Phones>,
    /// The feeds by key: "hp:<sink>" (Cue/HP to a pair of headphones) or "out:<sink>" (an output's M475A).
    feeds: HashMap<String, Feed>,
    /// The loudest sample sent in the last second (dBFS): Cue/HP, and each output.
    peak_db: f64,
    out_peak: HashMap<String, f64>,
    /// What the source of each feed carries, on each channel (dBFS, peak of 1 s): 6 channels for the Tap's 5.1 points.
    src_db: Vec<f64>,
    out_src: HashMap<String, Vec<f64>>,
    /// The plain HW OUT links (bus, sink), as `raw_links` last read them. The watcher reads them again each 5 s, and
    /// after each change it makes. Why: GET /api/headphones reads this copy, not pactl (#79: 25 ms to < 1 ms).
    links: Vec<(String, String)>,
}

/// The one state, made at the first call of `state`.
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

impl State {
    /// Makes a state with no outputs, headphones or feeds yet.
    fn new(settings: Settings, outputs: BTreeMap<String, OutSettings>) -> State {
        State { settings, outputs, present: Vec::new(), connected: Vec::new(), feeds: HashMap::new(), peak_db: -120.0, out_peak: HashMap::new(), src_db: Vec::new(), out_src: HashMap::new(), links: Vec::new() }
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
    .unwrap_or_else(|e| e.into_inner())
}

/// Gives the devices of the module (GET /api/plugins): the Cue/HP M475A (it feeds each pair of headphones), then
/// the M475A of each hardware output.
///
/// Why: the Tap lists each module's devices. The call is fast: it reads the state under its lock (no pactl). Before
/// the watcher starts, it gives only Cue/HP, idle.
pub fn devices() -> Vec<wbs_plugin::Device> {
    match STATE.get() {
        Some(m) => devices_of(&m.lock().unwrap_or_else(|e| e.into_inner())),
        None => devices_of(&State::new(Settings::default(), BTreeMap::new())),
    }
}

/// Gives the devices of a state. Why: `devices` and the tests use it.
fn devices_of(g: &State) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    let mut v = vec![Device {
        id: "cue-hp".into(),
        label: "M475A CUE/HP".into(),
        kind: "monitor".into(),
        on: g.feeds.keys().any(|k| k.starts_with("hp:")),
        reads: vec![g.settings.source.clone()],
        endpoints: vec!["/api/headphones".into()],
        extra: json!({"level": g.settings.level, "ceiling_db": g.settings.ceiling_db, "mute": g.settings.mute,
            "headphones": g.connected.iter().map(|p| json!({"sink": p.sink, "label": p.label, "kind": p.kind})).collect::<Vec<_>>()}),
        ..Default::default()
    }];
    let d = OutSettings::default();
    v.extend(g.present.iter().map(|o| {
        let s = &g.outputs.get(&o.sink).unwrap_or(&d).settings;
        Device {
            id: format!("m475a:{}", o.sink),
            label: format!("M475A {}", o.label),
            kind: "monitor".into(),
            on: g.feeds.contains_key(&format!("out:{}", o.sink)),
            reads: (!s.source.is_empty()).then(|| s.source.clone()).into_iter().collect(),
            endpoints: vec![format!("/api/headphones#{}", o.sink)],
            extra: json!({"sink": o.sink, "card": o.card, "card_name": o.card_name, "level": s.level, "mute": s.mute}),
            ..Default::default()
        }
    }));
    v
}

/// Gives the GET /api/headphones reply: the Cue/HP settings, the headphones, the outputs and the levels.
///
/// Why: the face polls it, and the parameters read it. It reads only the state under its lock (no pactl), so it
/// answers in less than 1 ms.
pub fn status() -> Value {
    status_of(&state())
}

/// Gives the status of a state. Why: `status` and the tests use it.
fn status_of(g: &State) -> Value {
    let links = &g.links;
    let soft = g.settings.soft_start;
    let ramping = |f: Option<&Feed>| soft && f.map(|f| f.since.elapsed().as_secs_f64() < RAMP_S).unwrap_or(false);
    let phones: Vec<Value> = g
        .connected
        .iter()
        .map(|p| {
            let feed = g.feeds.get(&format!("hp:{}", p.sink));
            json!({"sink": p.sink, "label": p.label, "kind": p.kind, "feeding": feed.is_some(), "ramping": ramping(feed)})
        })
        .collect();
    let outputs: Vec<Value> = g
        .present
        .iter()
        .map(|o| {
            let d = OutSettings::default();
            let s = g.outputs.get(&o.sink).unwrap_or(&d);
            let feed = g.feeds.get(&format!("out:{}", o.sink));
            // What reaches it: the input of its M475A and each plain HW OUT link from a Tap bus.
            let mut hears: Vec<&str> = links.iter().filter(|(_, k)| k == &o.sink).map(|(b, _)| b.as_str()).collect();
            if !s.settings.source.is_empty() && !hears.contains(&s.settings.source.as_str()) {
                hears.push(&s.settings.source);
            }
            json!({
                "sink": o.sink, "label": o.label, "card": o.card, "card_name": o.card_name,
                "level": s.settings.level, "ceiling_db": s.settings.ceiling_db, "source": s.settings.source,
                "mute": s.settings.mute, "mono": s.settings.mono, "dim": s.settings.dim, "hears": hears,
                "feeding": feed.is_some(), "ramping": ramping(feed),
                "peak_db": (g.out_peak.get(&o.sink).copied().unwrap_or(-120.0) * 10.0).round() / 10.0,
                "source_db": g.out_src.get(&o.sink).cloned().unwrap_or_default(),
            })
        })
        .collect();
    json!({
        "level": g.settings.level, "ceiling_db": g.settings.ceiling_db, "follow": g.settings.follow,
        "source": g.settings.source, "mute": g.settings.mute, "mono": g.settings.mono, "dim": g.settings.dim, "soft_start": g.settings.soft_start, "dim_db": DIM_DB,
        "sources": SOURCES.iter().map(|(b, l)| json!({"bus": b, "label": l})).collect::<Vec<_>>(),
        "safe_db": SAFE_DB, "ramp_s": RAMP_S, "ceiling_range": [CEILING_MIN, CEILING_MAX],
        "headphones": phones, "peak_db": (g.peak_db * 10.0).round() / 10.0, "source_db": g.src_db,
        "outputs": outputs,
    })
}

/// Applies a POST /api/headphones. Without "sink": the Cue/HP M475A. With "sink": that hardware output's M475A.
///
/// Why: the face and the parameters set the M475As through it. It matches the feeds at once and gives the status.
pub fn set(data: &serde_json::Map<String, Value>) -> Result<Value, String> {
    match data.get("sink") {
        None | Some(Value::Null) => {
            let mut g = state();
            let mut s = g.settings.clone();
            apply(&mut s, data, false)?;
            g.settings = s;
            save(&g);
        }
        Some(v) => {
            let sink = v.as_str().filter(|s| !s.is_empty()).ok_or("sink must be a hardware output name")?;
            set_output(sink, data)?;
        }
    }
    reconcile();
    Ok(status())
}

/// Applies a POST to one output's M475A. It gives back and takes over plain links, and sets the output volume.
///
/// Why: a new input must not double a plain link that already feeds the output.
fn set_output(sink: &str, data: &serde_json::Map<String, Value>) -> Result<(), String> {
    let (before, mut after) = {
        let g = state();
        if !g.present.iter().any(|o| o.sink == sink) && !g.outputs.contains_key(sink) {
            return Err(format!("no hardware output {sink}"));
        }
        let o = g.outputs.get(sink).cloned().unwrap_or_default();
        (o.clone(), o)
    };
    apply(&mut after.settings, data, true)?;
    let (old, new) = (before.settings.source.clone(), after.settings.source.clone());
    if old != new {
        // Give back the plain link that it took over, then take over the link of the new bus (no double feed).
        if !after.replaced.is_empty() && after.replaced != new {
            if let Err(e) = services::hardware().set(&format!("{}.monitor", after.replaced), sink, true) {
                wbs_log::warn("headphones", &format!("{sink}: give back {}: {e}", after.replaced));
            }
            after.replaced.clear();
        }
        if !new.is_empty() && raw_links().iter().any(|(b, k)| b == &new && k == sink) {
            match services::hardware().set(&format!("{new}.monitor"), sink, false) {
                Ok(_) => after.replaced = new.clone(),
                Err(e) => wbs_log::warn("headphones", &format!("{sink}: take over {new}: {e}")),
            }
        }
        wbs_log::info("headphones", &format!("{sink}: M475A input {} -> {}", if old.is_empty() { "off" } else { &old }, if new.is_empty() { "off" } else { &new }));
    }
    // The level, DIM and MUTE are the output's own volume (user, 2026-12-09: "the wheel does not adjust the volume":
    // Chrome and each other player sent straight to the output, not through the M475A's feed). Each sound on the
    // output follows.
    if before.settings.level != after.settings.level || before.settings.dim != after.settings.dim || before.settings.mute != after.settings.mute {
        sink_volume(sink, &after.settings);
    }
    let mut g = state();
    g.outputs.insert(sink.to_string(), after);
    save(&g);
    drop(g);
    if old != new {
        refresh_links();
    }
    Ok(())
}

/// Reads the plain HW OUT links again (one pactl call) and keeps them in the state.
///
/// Why: the status reads the kept copy. The watcher calls this each 5 s, and the API after it changes a link.
pub(crate) fn refresh_links() {
    let links = raw_links();
    state().links = links;
}

/// Tells if an output's M475A listens to `bus`.
///
/// Why: the patchbay asks it (through services::Headphones), for example to show that HW 1 is already on the speakers.
pub fn feeds_from(bus: &str) -> bool {
    state().outputs.values().any(|o| o.settings.source == bus)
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
/// the sound server says that a sink, a card or the server changed (`pactl subscribe`), and at least each 5 s.
///
/// Why: the plugin's `start` calls it. Headphones and sound cards come and go at any time. It polled
/// `pactl -f json list sinks` each 0.5 s, a process and a sound server request twice a second on an idle Tap
/// (Ward-Beck-Audio-Tap#38); now a plug is seen at once, and nothing runs while nothing changes.
pub fn start() {
    let bell: Arc<(Mutex<bool>, std::sync::Condvar)> = Arc::default();
    let b = bell.clone();
    thread::Builder::new()
        .name("headphones-ear".into())
        .spawn(move || loop {
            let child = std::process::Command::new("pactl")
                .arg("subscribe")
                .env("LC_ALL", "C")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(mut c) = child {
                if let Some(o) = c.stdout.take() {
                    use std::io::BufRead;
                    for l in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                        if about_outputs(&l) {
                            *b.0.lock().unwrap_or_else(|e| e.into_inner()) = true;
                            b.1.notify_one();
                        }
                    }
                }
                let _ = c.kill();
                let _ = c.wait();
            }
            // No pactl, or the sound server went away: try again later (the 5 s look still runs).
            thread::sleep(Duration::from_secs(2));
        })
        .ok();
    thread::Builder::new()
        .name("headphones".into())
        .spawn(move || loop {
            reconcile();
            let (m, cv) = &*bell;
            let g = m.lock().unwrap_or_else(|e| e.into_inner());
            let (mut g, _) = cv.wait_timeout_while(g, LOOK_EVERY, |rang| !*rang).unwrap_or_else(|e| e.into_inner());
            *g = false;
            drop(g);
            // A plug gives a few events at once: one look after them.
            thread::sleep(Duration::from_millis(100));
            *m.lock().unwrap_or_else(|e| e.into_inner()) = false;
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
        let mut g = State::new(Settings::default(), BTreeMap::new());
        assert_eq!(devices_of(&g).iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["cue-hp"]);
        g.present.push(HwOut { sink: "alsa_output.usb".into(), label: "USB Audio".into(), card: "1".into(), card_name: "USB".into() });
        let d = devices_of(&g);
        assert_eq!(d.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["cue-hp", "m475a:alsa_output.usb"]);
        assert!(d.iter().all(|d| d.kind == "monitor"));
        assert_eq!(d[0].reads, ["wbs_hw2"]);
    }

    #[test]
    fn sink_volume_follows_the_wheel() {
        let mut s = Settings { level: 1.0, ..Settings::default() };
        assert_eq!(sink_vol_arg(&s), "65536");
        s.level = 0.5; // -30 dB
        assert_eq!(sink_vol_arg(&s), "20724");
        s.dim = true; // -50 dB
        assert_eq!(sink_vol_arg(&s), "9619");
        s.level = 0.0;
        assert_eq!(sink_vol_arg(&s), "0");
    }

    #[test]
    fn finds_bluetooth_and_plugged_jacks_only() {
        let sinks: Vec<Value> = serde_json::from_str(r#"[
            {"name":"bluez_output.AA_BB.1","description":"WH-1000XM4","active_port":""},
            {"name":"alsa_output.pci-0000_00_1f.3.analog-stereo","description":"Built-in","active_port":"analog-output-headphones"},
            {"name":"alsa_output.pci-0000_01_00.1.hdmi","description":"HDMI","active_port":"hdmi-output-0"},
            {"name":"alsa_output.usb.analog-stereo","description":"USB","active_port":"analog-output-speaker"},
            {"name":"wbs_hw2","description":"TAP HW 2","active_port":""}]"#).unwrap();
        let p = find(&sinks);
        assert_eq!(p.iter().map(|p| p.kind).collect::<Vec<_>>(), ["bluetooth", "wired"]);
    }

    #[test]
    fn starts_safe_and_fades_up() {
        assert_eq!(ramp_db(0.0, -6.0), SAFE_DB);
        assert!((ramp_db(RAMP_S / 2.0, -6.0) - (SAFE_DB - 6.0) / 2.0).abs() < 1e-9);
        assert_eq!(ramp_db(RAMP_S, -6.0), -6.0);
        assert_eq!(knob_db(0.0), None, "the bottom of the knob is off");
        assert_eq!(knob_db(1.0), Some(0.0));
    }

    #[test]
    fn never_past_the_ceiling() {
        let ceil = 10f32.powf(-12.0 / 20.0);
        let mut lim = Limiter::new();
        for i in 0..48000 {
            let x = if i % 2 == 0 { 1.0 } else { -1.0 };
            let (mut l, mut r) = (x, x * 0.5);
            lim.frame(&mut l, &mut r, ceil);
            assert!(l.abs() <= ceil + 1e-6 && r.abs() <= ceil + 1e-6);
        }
        let (mut l, mut r) = (0.01f32, 0.01f32);
        let mut quiet = Limiter::new();
        quiet.frame(&mut l, &mut r, ceil);
        assert_eq!(l, 0.01, "quiet audio passes untouched");
    }

    fn obj(s: &str) -> serde_json::Map<String, Value> {
        serde_json::from_str::<Value>(s).unwrap().as_object().unwrap().clone()
    }

    #[test]
    fn every_other_output_gets_its_own_m475a() {
        let sinks: Vec<Value> = serde_json::from_str(r#"[
            {"name":"bluez_output.AA_BB.1","description":"WH-1000XM4","active_port":""},
            {"name":"alsa_output.pci-0000_01_00.1.hdmi","description":"HDMI","active_port":"hdmi-output-0",
             "properties":{"alsa.card":"0","alsa.card_name":"HDA NVidia"}},
            {"name":"alsa_output.platform-snd_aloop.0.analog-stereo","description":"Loopback","active_port":"",
             "properties":{"alsa.card":"4","alsa.card_name":"Loopback"}},
            {"name":"wbs_hw1","description":"TAP HW 1","active_port":""},
            {"name":"XTM_Audio_Sink","description":"XTM","active_port":""}]"#).unwrap();
        let o = outputs_of(&sinks, &find(&sinks));
        assert_eq!(o.iter().map(|o| o.sink.as_str()).collect::<Vec<_>>(),
            ["alsa_output.pci-0000_01_00.1.hdmi", "alsa_output.platform-snd_aloop.0.analog-stereo"]);
        assert_eq!((o[0].card.as_str(), o[0].card_name.as_str()), ("0", "HDA NVidia"));
    }

    #[test]
    fn an_output_m475a_starts_off_and_may_be_switched_off() {
        let mut s = OutSettings::default().settings;
        assert_eq!(s.source, "", "plays nothing until a key is pressed");
        apply(&mut s, &obj(r#"{"source":"wbs_hw1","level":0.8,"mute":true}"#), true).unwrap();
        assert_eq!((s.source.as_str(), s.level, s.mute), ("wbs_hw1", 0.8, true));
        apply(&mut s, &obj(r#"{"source":null}"#), true).unwrap();
        assert_eq!(s.source, "");
        apply(&mut s, &obj(r#"{"source":""}"#), true).unwrap();
        assert_eq!(s.source, "");
    }

    #[test]
    fn cue_hp_always_has_an_input_and_bad_values_change_nothing() {
        let mut s = Settings::default();
        assert!(apply(&mut s, &obj(r#"{"source":""}"#), false).is_err());
        assert!(apply(&mut s, &obj(r#"{"level":0.9,"source":"nowhere"}"#), true).is_err());
        assert_eq!(s, Settings::default(), "a refused body leaves the settings alone");
        apply(&mut s, &obj(r#"{"ceiling_db":-60,"level":3}"#), false).unwrap();
        assert_eq!((s.ceiling_db, s.level), (CEILING_MIN, 1.0));
    }

    #[test]
    fn saved_settings_keep_the_old_keys_and_add_outputs() {
        let v: Value = serde_json::from_str(r#"{"level":0.3,"ceiling_db":-18,"follow":true,"source":"wbs_hw1","mute":false,"mono":true,
            "outputs":{"alsa_output.hdmi":{"level":0.6,"ceiling_db":-6,"source":"wbs_hw1","mute":true,"mono":false,"replaced":"wbs_hw1"},
                       "alsa_output.usb":{"source":"bogus"}}}"#).unwrap();
        let (hp, outs) = parse_saved(Some(&v));
        assert_eq!((hp.level, hp.ceiling_db, hp.source.as_str(), hp.mono), (0.3, -18.0, "wbs_hw1", true));
        let h = &outs["alsa_output.hdmi"];
        assert_eq!((h.settings.level, h.settings.source.as_str(), h.settings.mute, h.replaced.as_str()), (0.6, "wbs_hw1", true, "wbs_hw1"));
        assert_eq!(outs["alsa_output.usb"].settings.source, "", "an unknown bus loads as off");
        let (hp0, outs0) = parse_saved(None);
        assert_eq!(hp0, Settings::default());
        assert!(outs0.is_empty());
    }

    #[test]
    fn status_hears_the_kept_links() {
        let mut g = State::new(Settings::default(), BTreeMap::new());
        g.present.push(HwOut { sink: "alsa_output.usb".into(), label: "USB Audio".into(), card: "1".into(), card_name: "USB".into() });
        g.links = vec![("wbs_hw1".into(), "alsa_output.usb".into()), ("wbs_hw2".into(), "alsa_output.hdmi".into())];
        let v = status_of(&g);
        assert_eq!(v["outputs"][0]["hears"], json!(["wbs_hw1"]), "only the links to that output");
        g.links.clear();
        assert_eq!(status_of(&g)["outputs"][0]["hears"], json!([]), "the status reads the kept copy, not pactl");
    }

    #[test]
    fn plan_cuts_the_gone_and_restarts_a_changed_input() {
        let r = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let running = r(&[("hp:bt", "wbs_hw2"), ("out:hdmi", "wbs_hw1"), ("out:usb", "wbs_hw1")]);
        let wanted = r(&[("hp:bt", "wbs_hw2"), ("out:hdmi", "wbs_meter_tap"), ("out:aloop", "wbs_hw1")]);
        let (stop, start) = plan(&running, &wanted);
        assert_eq!(stop, ["out:hdmi", "out:usb"]);
        assert_eq!(start, ["out:hdmi", "out:aloop"]);
        assert_eq!(plan(&wanted, &wanted), (vec![], vec![]));
    }
}
