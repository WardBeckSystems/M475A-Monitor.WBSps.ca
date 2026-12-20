// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The watcher and the feeds: it finds the headphones and the hardware outputs, adopts plain links, and runs one
//! feed thread for each pair of headphones and each output with an input.
//!
//! Why a separate file: the threads and the child processes (parec, pacat) are a different job from the API and the
//! settings. lib.rs uses `reconcile` (in `start` and after each POST).

use super::{find, knob_db, outputs_of, plan, ramp_db, raw_links, refresh_links, sink_volume, state, store::save, Feed, Limiter, Settings, Unit, DIM_DB, QUIET, QUIET_S, RATE, SAFE_DB};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use wbs_common::pactl::run_cmd;
use wbs_plugin::services;

/// Adopts each plain HW OUT link from a Tap bus (wbs_*) to an output whose M475A has no input. The M475A takes that
/// bus at unity (the level of the plain link, now limited by its ceiling), and the plain link goes.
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
    let present: Vec<String> = state().present.iter().map(|o| o.sink.clone()).collect();
    for sink in present {
        if state().outputs.get(&sink).is_some_and(|o| !o.settings.source.is_empty()) {
            continue;
        }
        let Some(bus) = links.iter().find(|(b, k)| k == &sink && b.starts_with("wbs_")).map(|(b, _)| b.clone()) else { continue };
        match services::hardware().set(&format!("{bus}.monitor"), &sink, false) {
            Ok(_) => {
                let mut g = state();
                let o = g.outputs.entry(sink.clone()).or_default();
                o.settings.source = bus.clone();
                o.settings.level = 1.0;
                o.replaced = bus.clone();
                let ceiling = o.settings.ceiling_db;
                save(&g);
                changed = true;
                wbs_log::info("headphones", &format!("{sink}: M475A adopts the plain link from {bus} (unity, ceiling {ceiling} dBFS)"));
            }
            Err(e) => wbs_log::warn("headphones", &format!("{sink}: adopt {bus}: {e}")),
        }
    }
    if changed {
        refresh_links();
    }
}

/// Matches the feeds to the headphones and outputs found now. It stops the feeds that are gone or changed and starts
/// the new ones (safe, from SAFE_DB). It also adopts plain links.
///
/// Why: the watcher calls it when an output changes and at least each 5 s, and lib.rs after each POST, so that a
/// change acts at once.
pub(super) fn reconcile() {
    // Read the plain links again (the module list is a pactl call), so that no output stays on a plain link. Each
    // call: the calls are 5 s apart now, or follow a change (Ward-Beck-Audio-Tap#38).
    adopt();
    let (code, out, _) = run_cmd(&["pactl", "-f", "json", "list", "sinks"]);
    let sinks: Vec<Value> = if code == 0 { serde_json::from_str::<Value>(&out).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default() } else { Vec::new() };
    let found = find(&sinks);
    let present = outputs_of(&sinks, &found);
    // An output seen for the first time (the Tap started, a screen plugged in): set its volume from its M475A, one time.
    {
        static SET: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let fresh: Vec<(String, Settings)> = {
            let g = state();
            let mut done = SET.lock().unwrap_or_else(|e| e.into_inner());
            let new: Vec<String> = present.iter().map(|o| o.sink.clone()).filter(|k| !done.contains(k)).collect();
            done.extend(new.iter().cloned());
            new.into_iter().filter_map(|k| g.outputs.get(&k).map(|x| (k.clone(), x.settings.clone()))).collect()
        };
        for (k, st) in fresh {
            sink_volume(&k, &st);
        }
    }
    let mut g = state();
    // What to feed: each pair of headphones from the bus of Cue/HP (while FOLLOW is on), and each present output
    // whose M475A has an input.
    let mut wanted: Vec<(String, String)> = Vec::new();
    let mut labels: HashMap<String, (Unit, String)> = HashMap::new();
    if g.settings.follow {
        for p in &found {
            let k = format!("hp:{}", p.sink);
            wanted.push((k.clone(), g.settings.source.clone()));
            labels.insert(k, (Unit::Hp, format!("{} ({})", p.label, p.kind)));
        }
    }
    for o in &present {
        if let Some(s) = g.outputs.get(&o.sink).filter(|s| !s.settings.source.is_empty()) {
            let k = format!("out:{}", o.sink);
            wanted.push((k.clone(), s.settings.source.clone()));
            labels.insert(k, (Unit::Out(o.sink.clone()), o.label.clone()));
        }
    }
    let running: Vec<(String, String)> = g.feeds.iter().map(|(k, f)| (k.clone(), f.source.clone())).collect();
    let (stop, start) = plan(&running, &wanted);
    // Gone (or not followed, or another input selected): stop at once.
    for k in stop {
        if let Some(f) = g.feeds.remove(&k) {
            f.stop.store(true, Ordering::SeqCst);
            wbs_log::info("headphones", &format!("{}: feed cut", f.label));
        }
    }
    // New: its own feed, which starts safe.
    for k in start {
        let Some((unit, label)) = labels.get(&k).cloned() else { continue };
        let Some(source) = wanted.iter().find(|w| w.0 == k).map(|w| w.1.clone()) else { continue };
        let sink = k.split_once(':').map(|x| x.1.to_string()).unwrap_or_default();
        // No feedback loop (user, 2026-12-19: "it is feeding back", "something should have prevented that local
        // feedback and loop"): a feed starts only when its bus is there (else parec took the default source, the
        // monitor of the very output it plays into), and never from the output it plays into.
        if source == sink {
            wbs_log::warn("headphones", &format!("{label} <- {source}: not fed, it is its own output (a loop)"));
            continue;
        }
        if !sinks.iter().any(|x| x.get("name").and_then(Value::as_str) == Some(source.as_str())) {
            wbs_log::info("headphones", &format!("{label} <- {source}: waits, {source} is not there yet"));
            continue;
        }
        // The SDP contract (user, 2026-12-19: "all pipewire and all hardware should be using SDP to signal
        // connections"): the feed is a link of the paths, held by its thread while it plays; a loop is refused.
        let Some(lk) = feed_link(&label, &source, &sink) else { continue };
        let stop = Arc::new(AtomicBool::new(false));
        wbs_log::info("headphones", &format!("{label} <- {source}: fading up from {SAFE_DB} dB"));
        if wbs_common::dry_run() {
            // A dry run plays nothing (the live Tap can feed the same headphones).
            println!("[DRY RUN] feed {source}.monitor -> {sink}");
            drop(lk);
        } else {
            let (st, src, u) = (stop.clone(), source.clone(), unit.clone());
            thread::Builder::new()
                .name("hp-feed".into())
                .spawn(move || {
                    let _link = lk;
                    feed(u, &sink, &src, st)
                })
                .ok();
        }
        g.feeds.insert(k, Feed { label, stop, since: Instant::now(), source });
    }
    g.connected = found;
    g.present = present;
}

/// Registers the feed `<source>.monitor` -> `sink` (parec | pacat) as a link of the paths (wbs_plugin::path::link).
/// Gives the Link to hold while the feed plays, or None (logged) when it is refused: a link into itself or one that
/// closes a loop (feedback). Why: the feed then shows in the SDP paths, and a loop is never started.
fn feed_link(label: &str, source: &str, sink: &str) -> Option<wbs_plugin::path::Link> {
    match wbs_plugin::path::link(&format!("{source}.monitor"), sink, format!("M475A {label} feed: parec | pacat")) {
        Ok(l) => Some(l),
        Err(e) => {
            wbs_log::warn("headphones", &format!("{label} <- {source}: not fed, {e}"));
            None
        }
    }
}

/// Starts a child process with stdin piped (`stdin`) or stdout piped. Why: parec reads and pacat plays.
fn spawn(args: &[&str], stdin: bool) -> Option<Child> {
    Command::new(args[0])
        .args(&args[1..])
        .stdin(if stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(if stdin { Stdio::null() } else { Stdio::piped() })
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Runs one feed until `stop`: the bus → knob → fade-in → limiter → the sink.
///
/// A 5.1 bus is read whole (each channel metered: `source_db`) and folded to stereo here, at the edge (ITU,
/// wbs_plugin::buses::fold_51). The feed reads the knob, MUTE, MONO and the ceiling from its M475A (`unit`) on each block.
///
/// Why: the ears get only the limited signal. One thread for each feed keeps one slow sink from stopping the others.
fn feed(unit: Unit, sink: &str, source: &str, stop: Arc<AtomicBool>) {
    let key = match &unit { Unit::Hp => format!("hp:{sink}"), Unit::Out(_) => format!("out:{sink}") };
    run_feed(unit, sink, source, stop.clone());
    // A feed that ended by itself (its bus went away, parec refused a fallback) leaves the list, so the next reconcile
    // can start it again; one stopped on purpose is already gone from it.
    let mut g = state();
    if g.feeds.get(&key).is_some_and(|f| Arc::ptr_eq(&f.stop, &stop)) {
        g.feeds.remove(&key);
        wbs_log::info("headphones", &format!("{key} <- {source}: feed ended; it starts again when {source} is there"));
    }
}

/// The body of one feed (see `feed`).
fn run_feed(unit: Unit, sink: &str, source: &str, stop: Arc<AtomicBool>) {
    let rate = RATE.to_string();
    let dev_in = format!("--device={source}.monitor");
    let dev_out = format!("--device={sink}");
    let fmt = ["--format=float32le", "--channels=2"];
    let name = if unit == Unit::Hp { "--property=media.name=wbs_hp_feed" } else { "--property=media.name=wbs_m475a_feed" };
    let nch = wbs_plugin::buses::bus_channels(source);
    let ch_in = format!("--channels={nch}");
    let map_in = format!("--channel-map={}", if nch == 6 { wbs_plugin::buses::MAP_51 } else { "front-left,front-right" });
    // never another source than the bus's monitor: no fallback to the default (the output's own monitor: a loop), no move
    let Some(mut rec) = spawn(&["parec", &dev_in, fmt[0], &ch_in, &map_in, &format!("--rate={rate}"), "--latency-msec=20",
        "--property=node.dont-fallback=true", "--property=node.dont-reconnect=true", "--property=node.dont-move=true"], false) else { return };
    let Some(mut play) = spawn(&["pacat", "--playback", &dev_out, fmt[0], fmt[1], &format!("--rate={rate}"), "--latency-msec=40",
        "--property=node.dont-reconnect=true", name, "--client-name=Ward-Beck TAP M475A"], true) else {
        wbs_sys::kill(rec.id(), wbs_sys::SIGTERM);
        let _ = rec.wait();
        return;
    };
    let (Some(mut src), Some(mut dst)) = (rec.stdout.take(), play.stdin.take()) else { return };
    let mut started = Instant::now();
    // The source went quiet (a browser tab closed, a player stopped) and came back: the soft start again, as if the
    // feed just started (user, 2026-12-09: "when the tab goes away and comes back we need that soft start").
    let mut quiet_since: Option<Instant> = None;
    let mut lim = Limiter::new();
    let mut buf = vec![0u8; 256 * 4 * nch]; // 256 float frames of the channels of the source.
    let mut out = vec![0u8; 256 * 8]; // 256 stereo float frames.
    let (mut peak, mut peak_at) = (0f32, Instant::now());
    let mut src_peak = vec![0f32; nch];
    while !stop.load(Ordering::SeqCst) {
        if src.read_exact(&mut buf).is_err() {
            break;
        }
        let Some((s, soft)) = ({
            let g = state();
            let soft = g.settings.soft_start;
            match &unit {
                Unit::Hp => Some(g.settings.clone()),
                Unit::Out(k) => g.outputs.get(k).map(|o| o.settings.clone()),
            }
            .map(|s| (s, soft))
        }) else { break };
        // An output's feed is at unity: its wheel, DIM and MUTE are the output's own volume (sink_volume), so they also
        // act on each other sound on the output. The headphones of Cue/HP keep them in the feed.
        let loud = buf.chunks_exact(4).any(|b| f32::from_le_bytes(b.try_into().unwrap()).abs() > QUIET);
        match (loud, quiet_since) {
            (false, None) => quiet_since = Some(Instant::now()),
            (true, Some(q)) => {
                if q.elapsed().as_secs_f64() >= QUIET_S {
                    started = Instant::now();
                    wbs_log::info("headphones", &format!("{source} back after {:.1} s quiet: fading up from {SAFE_DB} dB", q.elapsed().as_secs_f64()));
                }
                quiet_since = None;
            }
            _ => {}
        }
        let own = matches!(unit, Unit::Out(_));
        let (knob, ceil) = (if own { Some(0.0) } else { knob_db(s.level) }, 10f32.powf(s.ceiling_db as f32 / 20.0));
        let dim = if s.dim && !own { 10f32.powf(DIM_DB as f32 / 20.0) } else { 1.0 };
        let gain = dim * if s.mute && !own { 0.0 } else { knob.map(|k| 10f32.powf(if soft { ramp_db(started.elapsed().as_secs_f64(), k) } else { k } as f32 / 20.0)).unwrap_or(0.0) };
        for (i, fr) in buf.chunks_exact(4 * nch).enumerate() {
            let x = |c: usize| {
                let v = f32::from_le_bytes(fr[c * 4..c * 4 + 4].try_into().unwrap());
                if v.is_finite() { v } else { 0.0 }
            };
            for (c, p) in src_peak.iter_mut().enumerate() {
                *p = p.max(x(c).abs());
            }
            let (l0, r0) = if nch == 6 {
                let (l, r) = wbs_plugin::buses::fold_51(x(0) as f64, x(1) as f64, x(2) as f64, x(4) as f64, x(5) as f64);
                (l as f32, r as f32)
            } else {
                (x(0), x(1))
            };
            let mut l = l0 * gain;
            let mut r = r0 * gain;
            if !l.is_finite() || !r.is_finite() {
                (l, r) = (0.0, 0.0);
            }
            if s.mono {
                let m = 0.5 * (l + r);
                (l, r) = (m, m);
            }
            lim.frame(&mut l, &mut r, ceil);
            peak = peak.max(l.abs()).max(r.abs());
            out[i * 8..i * 8 + 4].copy_from_slice(&l.to_le_bytes());
            out[i * 8 + 4..i * 8 + 8].copy_from_slice(&r.to_le_bytes());
        }
        if dst.write_all(&out).is_err() {
            break;
        }
        if peak_at.elapsed() >= Duration::from_secs(1) {
            let db = 20.0 * (peak.max(1e-6) as f64).log10();
            let src: Vec<f64> = src_peak.iter().map(|p| (20.0 * (p.max(1e-6) as f64).log10() * 10.0).round() / 10.0).collect();
            match &unit {
                Unit::Hp => {
                    let mut g = state();
                    g.peak_db = db;
                    g.src_db = src;
                }
                Unit::Out(k) => {
                    let mut g = state();
                    g.out_peak.insert(k.clone(), db);
                    g.out_src.insert(k.clone(), src);
                }
            }
            (peak, peak_at) = (0.0, Instant::now());
            src_peak.iter_mut().for_each(|p| *p = 0.0);
        }
    }
    for c in [&mut rec, &mut play] {
        wbs_sys::kill(c.id(), wbs_sys::SIGTERM);
        let _ = c.wait();
    }
    // Nothing is monitored now: no channel bars.
    let mut g = state();
    match &unit {
        Unit::Hp => g.src_db.clear(),
        Unit::Out(k) => {
            g.out_src.remove(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::feed_link;
    use wbs_plugin::path::links;

    /// A feed is a link of the paths while held; a feed that would close a loop is refused (no feed started).
    #[test]
    fn a_feed_is_a_link_and_a_loop_is_refused() {
        let a = feed_link("test hp", "wbs_test_bus_a", "wbs_test_out_a").expect("a feed is a link");
        assert!(links().iter().any(|l| l.from == "pw:wbs_test_bus_a" && l.to == "pw:wbs_test_out_a"));
        assert!(feed_link("test hp", "wbs_test_out_a", "wbs_test_bus_a").is_none(), "a loop is refused");
        assert!(feed_link("test hp", "wbs_test_out_a", "wbs_test_out_a").is_none(), "into itself is refused");
        drop(a);
        assert!(!links().iter().any(|l| l.from == "pw:wbs_test_bus_a"));
    }
}
