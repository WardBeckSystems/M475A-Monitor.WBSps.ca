// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The watcher and the feeds: it finds the headphones and the hardware outputs, adopts plain links, and runs one
//! feed thread for each pair of headphones and each output with an input.
//!
//! Why a separate file: the threads and the child processes (parec, pacat) are a different job from the API (Application Programming
//! Interface) and the settings. lib.rs uses `reconcile` (in `start` and after each POST).

use super::listen::{self, Listener};
use super::{apply_volume, check_matrix, effective, feed_view, find, knob_decibels, outputs_of, preselect::TapFlows, report_flow, HearMix, plan, ramp_decibels, raw_links, refresh_links, state, store::save, Feed, GainGlide, HardwareOutput, Limiter, MatrixGlide, Settings, Unit, NORMAL_MATRIX, QUIET, QUIET_SECONDS, RATE, SAFE_DECIBELS};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use wbs_common::pactl::run_command;
use wbs_plugin::services;

/// Adopts each plain hardware output link from a Tap bus (wbs_*) to an output whose M475A has no input. The M475A
/// takes that bus at unity (the level of the plain link, now limited by its ceiling), and the plain link goes. The
/// output's own volume and mute stay as they are.
///
/// Why: each output is protected by its M475A (user, 2026-12-01). A dry run changes nothing. It keeps the links
/// that it read in the state (GET /api/headphones reads that copy), and reads them again after it changes one.
fn adopt() {
    let links = raw_links();
    state().links = links.clone();
    if wbs_common::dry_run() {
        return;
    }
    let mut changed = false;
    let present: Vec<String> = state().present.iter().map(|output| output.sink.clone()).collect();
    for sink in present {
        // An output that has an input, its own or the one of loudspeaker A that it follows, adopts nothing.
        let has_input = {
            let guard = state();
            effective(&guard.control_room, &guard.outputs, &sink).is_some_and(|settings| !settings.source.is_empty())
        };
        if has_input {
            continue;
        }
        let Some(bus) = links.iter().find(|(bus, linked_sink)| linked_sink == &sink && bus.starts_with("wbs_")).map(|(bus, _)| bus.clone()) else { continue };
        match services::hardware().set(&format!("{bus}.monitor"), &sink, false) {
            Ok(_) => {
                let mut guard = state();
                let output = guard.outputs.entry(sink.clone()).or_default();
                output.settings.source = bus.clone();
                output.replaced = bus.clone();
                let ceiling = output.settings.ceiling_decibels;
                save(&guard);
                changed = true;
                wbs_log::information("headphones", &format!("{sink}: M475A adopts the plain link from {bus} (ceiling {ceiling} dBFS)"));
            }
            Err(error) => wbs_log::warn("headphones", &format!("{sink}: adopt {bus}: {error}")),
        }
    }
    if changed {
        refresh_links();
    }
}

/// Gives back the plain link that an M475A took over from a sink that has no M475A any more (a loopback or virtual
/// sink, which had one before only physical outputs did), and switches its input off.
///
/// Why: that sink must go on hearing its bus.
fn give_back(listed: &[&str], kept: &[&str]) {
    let gone: Vec<(String, String)> = state()
        .outputs
        .iter()
        .filter(|(sink, output)| !output.replaced.is_empty() && listed.contains(&sink.as_str()) && !kept.contains(&sink.as_str()))
        .map(|(sink, output)| (sink.clone(), output.replaced.clone()))
        .collect();
    if wbs_common::dry_run() {
        return;
    }
    for (sink, bus) in gone {
        match services::hardware().set(&format!("{bus}.monitor"), &sink, true) {
            Ok(_) => {
                let mut guard = state();
                if let Some(output) = guard.outputs.get_mut(&sink) {
                    output.replaced.clear();
                    output.settings.source.clear();
                }
                save(&guard);
            }
            Err(error) => wbs_log::warn("headphones", &format!("{sink}: give back {bus}: {error}")),
        }
    }
}

/// Brings each output that has just appeared (the Tap started, a screen or a sound card plugged in) to what the operator
/// set on its M475A, one time. An output that nobody set stays as the computer has it.
///
/// Why: an output keeps its settings while it is away.
fn apply_held(present: &[HardwareOutput]) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut fresh: Vec<String> = {
        let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        seen.retain(|sink| present.iter().any(|output| &output.sink == sink));
        let new: Vec<String> = present.iter().map(|output| output.sink.clone()).filter(|sink| !seen.contains(sink)).collect();
        seen.extend(new.iter().cloned());
        new
    };
    // A pair of the control room came or went: the other pair opens or closes (control_room::playing_now). The state
    // takes the outputs that are there now first, because `apply_volume` asks which pair plays.
    {
        let mut guard = state();
        let before = guard.present_sinks();
        let now: Vec<String> = present.iter().map(|output| output.sink.clone()).collect();
        let room = guard.control_room.clone();
        guard.present = present.to_vec();
        if room.is_set() && room.playing_now(&before) != room.playing_now(&now) {
            let moved: Vec<String> = room.loudspeakers.iter().filter(|sink| now.contains(sink) && !fresh.contains(sink)).cloned().collect();
            fresh.extend(moved);
        }
    }
    for sink in fresh {
        // At once: the output has just appeared. Only what the operator holds goes out (lib.rs `apply_volume`).
        apply_volume(&sink, false);
    }
}

/// Matches the feeds to the headphones and outputs found now. It stops the feeds that are gone or changed and starts
/// the new ones (safe, from SAFE_DECIBELS). It also adopts plain links.
///
/// Why: the watcher calls it when an output changes and at least every 5 seconds, and lib.rs after each POST, so that
/// a change acts at once.
pub(super) fn reconcile() {
    // Read the plain links again (the module list is a pactl call), so that no output stays on a plain link. Each
    // call: the calls are 5 seconds apart now, or follow a change (Ward-Beck-Audio-Tap#38).
    adopt();
    let (code, out, _) = run_command(&["pactl", "-f", "json", "list", "sinks"]);
    let sinks: Vec<Value> = if code == 0 { serde_json::from_str::<Value>(&out).ok().and_then(|listing| listing.as_array().cloned()).unwrap_or_default() } else { Vec::new() };
    let found = find(&sinks);
    let present = outputs_of(&sinks, &found);
    apply_held(&present);
    let listed: Vec<&str> = sinks.iter().filter_map(|sink| sink["name"].as_str()).collect();
    let kept: Vec<&str> = present.iter().map(|output| output.sink.as_str()).chain(found.iter().map(|phones| phones.sink.as_str())).collect();
    give_back(&listed, &kept);
    let mut guard = state();
    // What to feed: each pair of headphones from the bus of Cue/HP (while FOLLOW is on), and each present output
    // whose M475A has an input.
    let mut wanted: Vec<(String, String)> = Vec::new();
    let mut labels: HashMap<String, (Unit, String)> = HashMap::new();
    if guard.settings.follow {
        for phones in &found {
            let key = format!("hp:{}", phones.sink);
            wanted.push((key.clone(), guard.settings.source.clone()));
            labels.insert(key, (Unit::CueHeadphones, format!("{} ({})", phones.label, phones.kind)));
        }
    }
    for output in &present {
        // Loudspeaker B of the control room is fed from the input of A: both feeds run, and only one sounds.
        if let Some(output_settings) = effective(&guard.control_room, &guard.outputs, &output.sink).filter(|output_settings| !output_settings.source.is_empty()) {
            let key = format!("out:{}", output.sink);
            wanted.push((key.clone(), output_settings.source.clone()));
            labels.insert(key, (Unit::Output(output.sink.clone()), output.label.clone()));
        }
    }
    let running: Vec<(String, String)> = guard.feeds.iter().map(|(key, feed)| (key.clone(), feed.source.clone())).collect();
    let (stop, start) = plan(&running, &wanted);
    // Gone (or not followed, or another input selected): stop at once.
    for key in stop {
        if let Some(feed) = guard.feeds.remove(&key) {
            feed.stop.store(true, Ordering::SeqCst);
            wbs_log::information("headphones", &format!("{}: feed cut", feed.label));
        }
    }
    // New: its own feed, which starts safe.
    for key in start {
        let Some((unit, label)) = labels.get(&key).cloned() else { continue };
        let Some(source) = wanted.iter().find(|wanted_feed| wanted_feed.0 == key).map(|wanted_feed| wanted_feed.1.clone()) else { continue };
        let sink = key.split_once(':').map(|(_, name)| name.to_string()).unwrap_or_default();
        // No feedback loop (user, 2026-12-19: "it is feeding back", "something should have prevented that local
        // feedback and loop"): a feed starts only when its bus is there (else parec took the default source, the
        // monitor of the very output it plays into), and never from the output it plays into.
        if source == sink {
            wbs_log::warn("headphones", &format!("{label} <- {source}: not fed, it is its own output (a loop)"));
            continue;
        }
        if !sinks.iter().any(|listed| listed.get("name").and_then(Value::as_str) == Some(source.as_str())) {
            wbs_log::information("headphones", &format!("{label} <- {source}: waits, {source} is not there yet"));
            continue;
        }
        // The SDP (Session Description Protocol) contract (user, 2026-12-19: "all pipewire and all hardware should be
        // using SDP to signal connections"): the feed is a link of the paths, held by its thread while it plays; a loop
        // is refused.
        let Some(path_link) = feed_link(&label, &source, &sink) else { continue };
        let stop = Arc::new(AtomicBool::new(false));
        wbs_log::information("headphones", &format!("{label} <- {source}: fading up from {SAFE_DECIBELS} dB"));
        if wbs_common::dry_run() {
            // A dry run plays nothing (the live Tap can feed the same headphones).
            println!("[DRY RUN] feed {source}.monitor -> {sink}");
            drop(path_link);
        } else {
            let (thread_stop, thread_source, thread_unit) = (stop.clone(), source.clone(), unit.clone());
            thread::Builder::new()
                .name("hp-feed".into())
                .spawn(move || {
                    let _link = path_link;
                    feed(thread_unit, &sink, &thread_source, thread_stop)
                })
                .ok();
        }
        guard.feeds.insert(key, Feed { label, stop, since: Instant::now(), source });
    }
    guard.connected = found;
    guard.present = present;
}

/// The console's PFL (pre-fader listen) and AFL (after-fader listen) bus in one feed.
///
/// Why: the feed plays it in front of its programme, and GET /api/headphones says so only while it does.
#[derive(Default)]
struct FeedListen {
    listener: Listener,
    /// The flow that the feed plays now, with its link of the paths.
    playing: Option<(&'static str, Option<wbs_plugin::path::Link>)>,
}

impl FeedListen {
    /// Takes the next block of the listen bus for the feed of `unit` to `sink`. `wanted`: the flow of the bus that the
    /// solo rule gives for the module now (solo.rs), or None.
    fn follow(&mut self, unit: &Unit, sink: &str, wanted: Option<&'static str>, frame_count: usize) {
        let listening = self.listener.take(wanted, frame_count);
        if listening == self.playing.as_ref().map(|(flow, _)| *flow) {
            return;
        }
        self.playing = listening.map(|flow| {
            let link = wbs_plugin::path::link(&format!("flow:{flow}"), sink, format!("M475A listen bus {flow}"));
            (flow, link.map_err(|error| wbs_log::warn("headphones", &error)).ok())
        });
        note_listening(unit, sink, listening);
    }

    /// Gives frame `frame_index` of what the feed plays.
    fn heard(&mut self, frame_index: usize, left: f32, right: f32) -> (f32, f32) {
        self.listener.heard(self.playing.is_some(), frame_index, left, right)
    }

    /// Holds the peak of each channel of what is heard: the source's channels, or the listen bus on the front pair.
    fn meter(&self, peaks: &mut [f32], sample: impl Fn(usize) -> f32, heard: [f32; 2]) {
        for (channel, peak) in peaks.iter_mut().enumerate() {
            let value = if self.playing.is_none() { sample(channel) } else { heard.get(channel).copied().unwrap_or(0.0) };
            *peak = peak.max(value.abs());
        }
    }
}

/// Notes which listen bus the feed to `sink` plays now (None: its programme). Why: GET /api/headphones says it.
fn note_listening(unit: &Unit, sink: &str, flow: Option<&str>) {
    let key = match unit { Unit::CueHeadphones => format!("hp:{sink}"), Unit::Output(_) => format!("out:{sink}") };
    let mut guard = state();
    match flow {
        Some(flow) => guard.listening.insert(key, listen::key_of(flow).to_string()),
        None => guard.listening.remove(&key),
    };
}

/// Registers the feed `<source>.monitor` -> `sink` (parec | pacat) as a link of the paths (wbs_plugin::path::link).
/// Gives the Link to hold while the feed plays, or None (logged) when it is refused: a link into itself or one that
/// closes a loop (feedback). Why: the feed then shows in the SDP (Session Description Protocol) paths, and a loop is
/// never started.
fn feed_link(label: &str, source: &str, sink: &str) -> Option<wbs_plugin::path::Link> {
    match wbs_plugin::path::link(&format!("{source}.monitor"), sink, format!("M475A {label} feed: parec | pacat")) {
        Ok(path_link) => Some(path_link),
        Err(error) => {
            wbs_log::warn("headphones", &format!("{label} <- {source}: not fed, {error}"));
            None
        }
    }
}

/// Starts a child process with stdin piped (`stdin`) or stdout piped. Why: parec reads and pacat plays.
fn spawn(command_line: &[&str], stdin: bool) -> Option<Child> {
    Command::new(command_line[0])
        .args(&command_line[1..])
        .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(if stdin { Stdio::null() } else { Stdio::piped() })
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Runs one feed until `stop`: the bus → knob → fade-in → limiter → the sink.
///
/// A 5.1 bus is read whole (each channel metered: `source_db`) and folded to stereo here, at the edge (ITU
/// (International Telecommunication Union), wbs_plugin::buses::fold_51). The feed reads the knob, MUTE, MONO and the
/// ceiling from its M475A (`unit`) on each block.
///
/// Why: the ears get only the limited signal. One thread for each feed keeps one slow sink from stopping the others.
fn feed(unit: Unit, sink: &str, source: &str, stop: Arc<AtomicBool>) {
    let key = match &unit { Unit::CueHeadphones => format!("hp:{sink}"), Unit::Output(_) => format!("out:{sink}") };
    run_feed(unit, sink, source, stop.clone());
    // A feed that ended by itself (its bus went away, parec refused a fallback) leaves the list, so the next reconcile
    // can start it again; one stopped on purpose is already gone from it.
    let mut guard = state();
    if guard.feeds.get(&key).is_some_and(|running| Arc::ptr_eq(&running.stop, &stop)) {
        guard.feeds.remove(&key);
        wbs_log::information("headphones", &format!("{key} <- {source}: feed ended; it starts again when {source} is there"));
    }
}

/// Gives the gain of a feed for one block (linear): the wheel, the soft start, DIM by its own depth, and MUTE.
///
/// `own`: the feed of a hardware output, at unity (its wheel, DIM and MUTE are the output's own volume).
/// `soft_seconds`: the time since the soft start began (None: no soft start).
///
/// Why: `run_feed` glides to this gain, so the sum is in one place and the tests check it alone.
pub(super) fn feed_gain(settings: &Settings, own: bool, soft_seconds: Option<f64>) -> f32 {
    if own {
        return soft_seconds.map(|elapsed| 10f32.powf(ramp_decibels(elapsed, 0.0) as f32 / 20.0)).unwrap_or(1.0);
    }
    let Some(knob) = knob_decibels(settings.level).filter(|_| !settings.mute) else { return 0.0 };
    let ramped = soft_seconds.map(|elapsed| ramp_decibels(elapsed, knob)).unwrap_or(knob);
    10f32.powf((ramped + if settings.dim { settings.dim_decibels } else { 0.0 }) as f32 / 20.0)
}

/// Gives the gain of a feed for one block with what a LOGIC program asks now (solo.rs): its MUTE and DIM are joined
/// with the operator's own keys.
///
/// Why: the keys of the operator are never written, so they are as before when the trigger lets go.
fn solo_feed_gain(settings: &Settings, solo: &wbs_rackio::listen::SoloNow, own: bool, soft_seconds: Option<f64>) -> f32 {
    if own {
        feed_gain(settings, own, soft_seconds) * super::solo::output_gain(settings, solo)
    } else {
        feed_gain(&super::solo::joined(settings, solo), own, soft_seconds)
    }
}

/// The body of one feed (see `feed`).
fn run_feed(unit: Unit, sink: &str, source: &str, stop: Arc<AtomicBool>) {
    let rate = RATE.to_string();
    let device_in = format!("--device={source}.monitor");
    let device_out = format!("--device={sink}");
    let format_flags = ["--format=float32le", "--channels=2"];
    let name = if unit == Unit::CueHeadphones { "--property=media.name=wbs_hp_feed" } else { "--property=media.name=wbs_m475a_feed" };
    let channel_count = wbs_plugin::buses::bus_channels(source);
    let channels_in = format!("--channels={channel_count}");
    let map_in = format!("--channel-map={}", if channel_count == 6 { wbs_plugin::buses::MAP_51 } else { "front-left,front-right" });
    // never another source than the bus's monitor: no fallback to the default (the output's own monitor: a loop), no move
    let Some(mut recorder) = spawn(&["parec", &device_in, format_flags[0], &channels_in, &map_in, &format!("--rate={rate}"), "--latency-msec=20",
        "--property=node.dont-fallback=true", "--property=node.dont-reconnect=true", "--property=node.dont-move=true"], false) else { return };
    let Some(mut play) = spawn(&["pacat", "--playback", &device_out, format_flags[0], format_flags[1], &format!("--rate={rate}"), "--latency-msec=40",
        "--property=node.dont-reconnect=true", name, "--client-name=Ward-Beck TAP M475A"], true) else {
        wbs_sys::kill(recorder.id(), wbs_sys::SIGTERM);
        let _ = recorder.wait();
        return;
    };
    let (Some(mut source_stream), Some(mut destination)) = (recorder.stdout.take(), play.stdin.take()) else { return };
    let mut started = Instant::now();
    // The source went quiet (a browser tab closed, a player stopped) and came back: the soft start again, as if the
    // feed just started (user, 2026-12-09: "when the tab goes away and comes back we need that soft start").
    let mut quiet_since: Option<Instant> = None;
    let mut limiter = Limiter::new();
    // The gain glides to each new value in 10 milliseconds (DIM, MUTE, the wheel: no click). A soft start jumps down.
    let mut glide = GainGlide::new(0.0);
    // MONO and the checks (CUT L, CUT R, the polarity of the right side) are one matrix, which glides too.
    let mut matrix = MatrixGlide::new(NORMAL_MATRIX);
    let mut soft_start_now = true;
    // HEAR: a pre-select flow in place of the input, faded in and out with no restart (preselect.rs).
    let mut hear = HearMix::new();
    let mut input_block = vec![0u8; 256 * 4 * channel_count]; // 256 float frames of the channels of the source.
    let mut out = vec![0u8; 256 * 8]; // 256 stereo float frames.
    let (mut peak, mut peak_at) = (0f32, Instant::now());
    let mut source_peak = vec![0f32; channel_count];
    let mut listen = FeedListen::default();
    while !stop.load(Ordering::SeqCst) {
        if source_stream.read_exact(&mut input_block).is_err() {
            break;
        }
        let Some(view) = feed_view(&unit) else { break };
        let (settings, soft) = (&view.settings, view.soft);
        hear.block(view.hear.as_deref(), sink, &TapFlows, 256);
        // An output's feed is at unity: its wheel, DIM and MUTE are the output's own volume (output_volume.rs), so they also
        // act on each other sound on the output. The headphones of Cue/HP keep them in the feed.
        // While a pre-select is heard, the input does not count: its silence must not start the fade-in again.
        let loud = view.hear.is_some() || input_block.chunks_exact(4).any(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()).abs() > QUIET);
        match (loud, quiet_since) {
            (false, None) => quiet_since = Some(Instant::now()),
            (true, Some(quiet_start)) => {
                if quiet_start.elapsed().as_secs_f64() >= QUIET_SECONDS {
                    started = Instant::now();
                    soft_start_now = true;
                    wbs_log::information("headphones", &format!("{source} back after {:.1} s quiet: fading up from {SAFE_DECIBELS} dB", quiet_start.elapsed().as_secs_f64()));
                }
                quiet_since = None;
            }
            _ => {}
        }
        // The feed plays `source`: a new selection starts another feed.
        listen.follow(&unit, sink, view.solo.bus.map(|bus| bus.flow()), input_block.len() / (4 * channel_count));
        let own = matches!(unit, Unit::Output(_));
        let ceiling = 10f32.powf(settings.ceiling_decibels as f32 / 20.0);
        // The pair of the control room that does not play runs at zero.
        let block_gain = if view.open { solo_feed_gain(settings, &view.solo, own, soft.then(|| started.elapsed().as_secs_f64())) } else { 0.0 };
        if std::mem::take(&mut soft_start_now) { glide.jump(block_gain) } else { glide.toward(block_gain) }
        matrix.toward(check_matrix(settings));
        for (frame_index, frame) in input_block.chunks_exact(4 * channel_count).enumerate() {
            let sample = |channel: usize| {
                let value = f32::from_le_bytes(frame[channel * 4..channel * 4 + 4].try_into().unwrap());
                if value.is_finite() { value } else { 0.0 }
            };
            let (programme_left, programme_right) = if channel_count == 6 {
                let (left, right) = wbs_plugin::buses::fold_51(sample(0) as f64, sample(1) as f64, sample(2) as f64, sample(4) as f64, sample(5) as f64);
                (left as f32, right as f32)
            } else {
                (sample(0), sample(1))
            };
            // The listening order: PFL or AFL of the console first, then the HEAR key, then the INPUT.
            let (programme_left, programme_right) = hear.frame(frame_index, (programme_left, programme_right));
            let (left_in, right_in) = listen.heard(frame_index, programme_left, programme_right);
            listen.meter(&mut source_peak, sample, [left_in, right_in]);
            let gain = glide.next_gain();
            let (mut left, mut right) = matrix.frame(left_in * gain, right_in * gain);
            if !left.is_finite() || !right.is_finite() {
                (left, right) = (0.0, 0.0);
            }
            limiter.frame(&mut left, &mut right, ceiling);
            peak = peak.max(left.abs()).max(right.abs());
            out[frame_index * 8..frame_index * 8 + 4].copy_from_slice(&left.to_le_bytes());
            out[frame_index * 8 + 4..frame_index * 8 + 8].copy_from_slice(&right.to_le_bytes());
        }
        if destination.write_all(&out).is_err() {
            break;
        }
        if peak_at.elapsed() >= Duration::from_secs(1) {
            let peak_decibels = 20.0 * (peak.max(1e-6) as f64).log10();
            let channel_decibels: Vec<f64> = source_peak.iter().map(|channel_peak| (20.0 * (channel_peak.max(1e-6) as f64).log10() * 10.0).round() / 10.0).collect();
            match &unit {
                Unit::CueHeadphones => {
                    let mut guard = state();
                    guard.peak_decibels = peak_decibels;
                    guard.source_decibels = channel_decibels;
                }
                Unit::Output(output_sink) => {
                    let mut guard = state();
                    guard.output_peak_decibels.insert(output_sink.clone(), peak_decibels);
                    guard.output_source_decibels.insert(output_sink.clone(), channel_decibels);
                }
            }
            if let Some((flow, stopped)) = hear.stopped() {
                report_flow(flow, stopped);
            }
            (peak, peak_at) = (0.0, Instant::now());
            source_peak.iter_mut().for_each(|channel_peak| *channel_peak = 0.0);
        }
    }
    for child in [&mut recorder, &mut play] {
        wbs_sys::kill(child.id(), wbs_sys::SIGTERM);
        let _ = child.wait();
    }
    note_listening(&unit, sink, None);
    // Nothing is monitored now: no channel bars.
    let mut guard = state();
    match &unit {
        Unit::CueHeadphones => guard.source_decibels.clear(),
        Unit::Output(output_sink) => {
            guard.output_source_decibels.remove(output_sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{feed_gain, feed_link, GainGlide, Settings};
    use wbs_plugin::path::links;

    /// DIM lowers the Cue/HP feed by the M475A's own depth; an output's feed stays at unity (its volume does it).
    #[test]
    fn the_feed_gain_uses_the_depth_of_its_own_monitor_module() {
        let mut settings = Settings { level: 1.0, ..Settings::default() };
        assert_eq!(feed_gain(&settings, false, None), 1.0);
        settings.dim = true;
        assert!((feed_gain(&settings, false, None) - 0.1).abs() < 1e-6, "20 decibels at the start");
        settings.dim_decibels = -30.0;
        assert!((feed_gain(&settings, false, None) - 10f32.powf(-1.5)).abs() < 1e-6);
        assert_eq!(feed_gain(&settings, true, None), 1.0, "an output's feed is at unity");
        settings.mute = true;
        assert_eq!(feed_gain(&settings, false, None), 0.0);
        settings.mute = false;
        assert!((feed_gain(&settings, false, Some(0.0)) - 10f32.powf((-40.0 - 30.0) / 20.0)).abs() < 1e-6, "a soft start begins at the safe level, dimmed");
    }

    /// DIM on and off never move the gain by more than one glide step for each frame, and end on the gain; a soft
    /// start jumps.
    #[test]
    fn dim_glides_and_a_soft_start_jumps() {
        let mut settings = Settings { level: 1.0, ..Settings::default() };
        let mut glide = GainGlide::new(0.0);
        glide.jump(feed_gain(&settings, false, None));
        assert_eq!(glide.next_gain(), 1.0, "a jump is there at the next frame");
        for dim in [true, false, true] {
            settings.dim = dim;
            let target = feed_gain(&settings, false, None);
            let mut before = glide.next_gain();
            let largest = GainGlide::largest_step(target - before) + 1e-6;
            let mut frames = 0;
            // Blocks of 256 frames, as the feed: `toward` at each block, `next` at each frame.
            for _block in 0..4 {
                glide.toward(target);
                for _frame in 0..256 {
                    let gain = glide.next_gain();
                    assert!((gain - before).abs() <= largest, "a step of {} at frame {frames}", gain - before);
                    before = gain;
                    frames += 1;
                }
            }
            assert_eq!(before, target, "the glide ends exactly on the gain");
        }
        // Half way, 10 milliseconds are not over: the gain is between the two.
        settings.dim = false;
        glide.toward(feed_gain(&settings, false, None));
        let middle = (0..240).map(|_| glide.next_gain()).last().unwrap();
        assert!(middle > 0.2 && middle < 0.9, "half way after 5 milliseconds: {middle}");
    }

    /// A feed is a link of the paths while held; a feed that would close a loop is refused (no feed started).
    #[test]
    fn a_feed_is_a_link_and_a_loop_is_refused() {
        let held = feed_link("test hp", "wbs_test_bus_a", "wbs_test_out_a").expect("a feed is a link");
        assert!(links().iter().any(|link| link.from == "pw:wbs_test_bus_a" && link.to == "pw:wbs_test_out_a"));
        assert!(feed_link("test hp", "wbs_test_out_a", "wbs_test_bus_a").is_none(), "a loop is refused");
        assert!(feed_link("test hp", "wbs_test_out_a", "wbs_test_out_a").is_none(), "into itself is refused");
        drop(held);
        assert!(!links().iter().any(|link| link.from == "pw:wbs_test_bus_a"));
    }
}
