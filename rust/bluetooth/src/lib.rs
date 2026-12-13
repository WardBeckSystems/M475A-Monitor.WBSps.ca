// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Bluetooth: the module that finds and connects the Bluetooth devices around the Tap. The XTM shows it on M498
//! faces in the MONITORING rack.
//!
//! Why: the user listens on Bluetooth headphones. The Cue/HP M475A (crate wbs-headphones) feeds them only when they
//! are connected, so the XTM must connect them.
//!
//! - Linux (BlueZ): one long-lived `bluetoothctl` child. Its event stream ([NEW] / [CHG] / [DEL]) keeps the device
//!   list live. `info` fills in each device.
//! - A scan runs only when the user asks for it, and stops after SCAN_SECS: an inquiry scan makes the A2DP audio of
//!   connected headphones worse.
//! - The default agent answers Just-Works pairing. The module accepts a passkey confirmation only while a pair that
//!   this Tap asked for is pending.
//!
//! This file holds the state, the API and the start. Other files:
//! - client.rs: the bluetoothctl child, its commands, and the scan timer.
//! - parse.rs: the parser of the bluetoothctl output.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/bluetooth: {available, reason?, controller{address,name,powered,discovering}, scanning, scan_left,
//!   devices[{address,name,named,icon,rssi,battery,paired,trusted,connected,audio}], events[{t,msg}], dry_run}
//! - POST /api/bluetooth: {scan: bool} | {power: bool} | {address, action: "connect"|"disconnect"|"pair"|"trust"|
//!   "untrust"|"forget"}. "connect" trusts and pairs first when necessary.
//! - Under WBS_DRY_RUN, only the scan runs. The module refuses device actions.

mod client;
mod parse;
pub mod plugin;
pub use plugin::plug;

use client::{client_loop, controller_show, send, watch_loop};
use parse::valid_mac;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use wbs_common::now_f64;

/// The time of a scan, in seconds. Why: a long scan makes the audio of connected headphones worse.
const SCAN_SECS: u64 = 60;
/// The number of events kept. Why: the face shows the last events, and the memory must not grow.
const EVENTS: usize = 100;
/// The log area of the module.
const AREA: &str = "Bluetooth";

/// One Bluetooth device, as bluetoothctl reports it. Why: the status and the devices list show it.
#[derive(Default, Clone)]
struct Device {
    name: String,
    icon: String,
    rssi: Option<i64>,
    battery: Option<i64>,
    paired: bool,
    trusted: bool,
    connected: bool,
    audio: bool,
}

/// The Bluetooth controller (the radio) of the host.
#[derive(Default)]
struct Controller {
    address: String,
    name: String,
    powered: bool,
    discovering: bool,
}

/// The state of the module: the client, the controller, the devices, the scan, the pending pair and the events.
///
/// Why: the API, the parser and the threads share it.
#[derive(Default)]
struct State {
    running: bool,
    reason: String,
    controller: Controller,
    devices: BTreeMap<String, Device>,
    scan_until: Option<Instant>,
    pair_pending: Option<(String, Instant)>,
    events: VecDeque<(f64, String)>,
}

/// Gives the one state (made at the first call).
fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default()))
}
/// Gives the locked state. A poisoned lock is used as it is. Why: a panic in one thread must not stop the module.
fn st() -> std::sync::MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|e| e.into_inner())
}

/// Logs an event and keeps it in the list (max. EVENTS). Why: the face shows what happened to the devices.
fn event(s: &mut State, msg: String) {
    wbs_log::info(AREA, &msg);
    s.events.push_back((now_f64(), msg));
    while s.events.len() > EVENTS {
        s.events.pop_front();
    }
}

/// Starts the module: the bluetoothctl client thread and the scan timer thread (Linux, with bluez only).
///
/// Why: the plugin's `start` calls it. Without BlueZ, the status gives the reason.
pub fn start() {
    if !cfg!(target_os = "linux") {
        st().reason = "Bluetooth discovery is BlueZ (Linux) only in this build".into();
        return;
    }
    if !wbs_common::which("bluetoothctl") {
        st().reason = "bluetoothctl not found (install bluez)".into();
        return;
    }
    // The client starts on the first request (wbs_common::demand). It clears the reason when bluetoothctl runs.
    st().reason = "asleep: nothing wants the Tap".into();
    std::thread::Builder::new().name("bluetooth".into()).spawn(client_loop).ok();
    std::thread::Builder::new().name("bluetooth-scan".into()).spawn(watch_loop).ok();
}

/// Gives the JSON of a device at address `a`. A device whose name is its address has no name.
///
/// Why: the status and the devices list show devices in the same form.
fn device_json(a: &str, d: &Device) -> Value {
    let named = !d.name.is_empty() && d.name.replace('-', ":") != a;
    // The BLE side of headphones calls itself "LE_<name>": show the name.
    let name = d.name.strip_prefix("LE_").unwrap_or(&d.name);
    json!({
        "address": a,
        "name": if named { name } else { "" },
        "named": named,
        "icon": d.icon,
        "rssi": d.rssi,
        "battery": d.battery,
        "paired": d.paired,
        "trusted": d.trusted,
        "connected": d.connected,
        "audio": d.audio,
    })
}

/// Gives the GET /api/bluetooth reply: the controller, the scan, the sorted devices and the events.
///
/// Why: the face polls it to draw the device strips.
pub fn status() -> Value {
    let s = st();
    let mut devs: Vec<(&String, &Device)> = s.devices.iter().collect();
    // Connected first, then paired, then the strongest signal. Devices with no name are last.
    devs.sort_by_key(|(a, d)| {
        let named = !d.name.is_empty() && d.name.replace('-', ":") != **a;
        (!d.connected, !d.paired, !named, -(d.rssi.unwrap_or(-200)))
    });
    let mut v = json!({
        "available": s.running,
        "controller": {
            "address": s.controller.address,
            "name": s.controller.name,
            "powered": s.controller.powered,
            "discovering": s.controller.discovering,
        },
        "scanning": s.scan_until.is_some(),
        "scan_left": s.scan_until.map(|t| t.saturating_duration_since(Instant::now()).as_secs()).unwrap_or(0),
        "devices": devs.iter().map(|(a, d)| device_json(a, d)).collect::<Vec<_>>(),
        "events": s.events.iter().map(|(t, m)| json!({"t": t, "msg": m})).collect::<Vec<_>>(),
        "dry_run": wbs_common::dry_run(),
    });
    if !s.reason.is_empty() {
        v["reason"] = json!(s.reason);
    }
    v
}

/// Gives the devices of the module (GET /api/plugins): the controller, then each paired or connected device (not each
/// device that a scan heard).
///
/// Why: the Tap lists each module's devices. The call is fast: it reads the state under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    devices_of(&st())
}

/// Gives the devices of a state. Why: `devices` and the tests use it.
fn devices_of(s: &State) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    let mut v = vec![Device {
        id: "controller".into(),
        label: if s.controller.name.is_empty() { "BLUETOOTH".into() } else { s.controller.name.clone() },
        kind: "bluetooth-controller".into(),
        on: s.running && s.controller.powered,
        endpoints: vec!["/api/bluetooth".into()],
        extra: json!({"address": s.controller.address, "scanning": s.scan_until.is_some(), "devices": s.devices.len()}),
        ..Default::default()
    }];
    v.extend(s.devices.iter().filter(|(_, d)| d.paired || d.connected).map(|(a, d)| {
        let j = device_json(a, d);
        Device {
            id: format!("bt-{a}"),
            label: j["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(a).to_string(),
            kind: if d.audio { "bluetooth-audio".into() } else { "bluetooth-device".into() },
            on: d.connected,
            endpoints: vec![format!("/api/bluetooth#{a}")],
            extra: j,
            ..Default::default()
        }
    }));
    v
}

/// Applies a POST /api/bluetooth: scan, power, or a device action. It gives the status.
///
/// Why: the keys on the face send it. Device actions run in order on their own thread, because pair and connect take
/// seconds.
pub fn control(body: &Map<String, Value>) -> Result<Value, String> {
    if let Some(on) = body.get("scan").and_then(Value::as_bool) {
        send(if on { "scan on" } else { "scan off" })?;
        let mut s = st();
        s.scan_until = on.then(|| Instant::now() + Duration::from_secs(SCAN_SECS));
        event(&mut s, if on { format!("scanning ({SCAN_SECS} s)") } else { "scan stopped".into() });
        drop(s);
        return Ok(status());
    }
    if let Some(on) = body.get("power").and_then(Value::as_bool) {
        if wbs_common::dry_run() {
            return Err("dry run: the radio is left as it is".into());
        }
        send(if on { "power on" } else { "power off" })?;
        std::thread::sleep(Duration::from_millis(300));
        controller_show();
        return Ok(status());
    }
    let a = body.get("address").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
    if !valid_mac(&a) {
        return Err("address must be a Bluetooth address (AA:BB:CC:DD:EE:FF)".into());
    }
    let act = body.get("action").and_then(Value::as_str).unwrap_or("");
    if wbs_common::dry_run() {
        return Err(format!("dry run: {act} {a} not sent"));
    }
    let d = st().devices.get(&a).cloned().unwrap_or_default();
    let cmds: Vec<String> = match act {
        "connect" => {
            let mut v = Vec::new();
            if !d.trusted {
                v.push(format!("trust {a}"));
            }
            if !d.paired {
                v.push(format!("pair {a}"));
            }
            v.push(format!("connect {a}"));
            v
        }
        "pair" => vec![format!("trust {a}"), format!("pair {a}")],
        "disconnect" => vec![format!("disconnect {a}")],
        "trust" => vec![format!("trust {a}")],
        "untrust" => vec![format!("untrust {a}")],
        "forget" => vec![format!("remove {a}")],
        _ => return Err(format!("unknown action '{act}' (connect, disconnect, pair, trust, untrust, forget)")),
    };
    {
        let mut s = st();
        if cmds.iter().any(|c| c.starts_with("pair ")) {
            s.pair_pending = Some((a.clone(), Instant::now()));
        }
        let n = if d.name.is_empty() { a.clone() } else { d.name.clone() };
        event(&mut s, format!("{act} {n}"));
    }
    // Pair and connect take seconds: send them in order on another thread, not on the request thread.
    wbs_plugin::spawn_named("bluetooth-cmds", move || {
        for c in cmds {
            if send(&c).is_err() {
                return;
            }
            let wait = if c.starts_with("pair ") { 8 } else if c.starts_with("connect ") { 2 } else { 0 };
            std::thread::sleep(Duration::from_millis(300 + wait * 1000));
        }
        let _ = send(&format!("info {a}"));
    });
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_the_controller_then_paired_ones() {
        let mut s = State::default();
        assert_eq!(devices_of(&s).iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["controller"]);
        s.devices.insert("AA:BB:CC:DD:EE:01".into(), Device { name: "Phones".into(), paired: true, audio: true, ..Default::default() });
        s.devices.insert("AA:BB:CC:DD:EE:02".into(), Device { name: "Nearby".into(), ..Default::default() });
        let d = devices_of(&s);
        assert_eq!(d.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["controller", "bt-AA:BB:CC:DD:EE:01"]);
        assert_eq!((d[1].label.as_str(), d[1].kind.as_str()), ("Phones", "bluetooth-audio"));
    }
}
