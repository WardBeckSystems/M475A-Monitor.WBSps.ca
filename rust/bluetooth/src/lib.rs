// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Bluetooth: the module that finds and connects the Bluetooth devices around the Tap. The XTM (Ward-Beck XTM console) shows it on M498
//! faces in the MONITORING rack.
//!
//! Why: the user listens on Bluetooth headphones. The Cue/HP M475A (crate wbs-headphones) feeds them only when they
//! are connected, so the XTM must connect them.
//!
//! - Linux (BlueZ): one long-lived `bluetoothctl` child. Its event stream (`[NEW]` / `[CHG]` (change) / `[DEL]` (delete)) keeps the device
//!   list live. `info` fills in each device.
//! - A scan runs only when the user asks for it, and stops after SCAN_SECONDS: an inquiry scan makes the A2DP (Advanced Audio Distribution Profile) audio of
//!   connected headphones worse.
//! - The default agent answers Just-Works pairing. The module accepts a passkey confirmation only while a pair that
//!   this Tap asked for is pending.
//!
//! This file holds the state, the API (Application Programming Interface) and the start. Other files:
//! - client.rs: the bluetoothctl child, its commands, and the scan timer.
//! - parse.rs: the parser of the bluetoothctl output.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/bluetooth: {available, reason?, controller{address,name,powered,discovering}, scanning, scan_left,
//!   devices[{address,name,named,icon,rssi,battery,paired,trusted,connected,audio}], events[{`t`,`msg`}], dry_run}
//! - POST /api/bluetooth: {scan: boolean} | {power: boolean} | {address, action: "connect"|"disconnect"|"pair"|"trust"|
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
use wbs_common::now_seconds;

/// The time of a scan, in seconds. Why: a long scan makes the audio of connected headphones worse.
const SCAN_SECONDS: u64 = 60;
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
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State::default()))
}
/// Gives the locked state. A poisoned lock is used as it is. Why: a panic in one thread must not stop the module.
fn st() -> std::sync::MutexGuard<'static, State> {
    state().lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Logs an event and keeps it in the list (at most EVENTS). Why: the face shows what happened to the devices.
fn event(state: &mut State, message: String) {
    wbs_log::information(AREA, &message);
    state.events.push_back((now_seconds(), message));
    while state.events.len() > EVENTS {
        state.events.pop_front();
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

/// Gives the JSON (JavaScript Object Notation) of a device at `address`. A device whose name is its address has no name.
///
/// Why: the status and the devices list show devices in the same form.
fn device_json(address: &str, device: &Device) -> Value {
    let named = !device.name.is_empty() && device.name.replace('-', ":") != address;
    // The BLE (Bluetooth Low Energy) side of headphones calls itself "LE_<name>": show the name.
    let name = device.name.strip_prefix("LE_").unwrap_or(&device.name);
    json!({
        "address": address,
        "name": if named { name } else { "" },
        "named": named,
        "icon": device.icon,
        "rssi": device.rssi,
        "battery": device.battery,
        "paired": device.paired,
        "trusted": device.trusted,
        "connected": device.connected,
        "audio": device.audio,
    })
}

/// Gives the GET /api/bluetooth reply: the controller, the scan, the sorted devices and the events.
///
/// Why: the face polls it to draw the device strips.
pub fn status() -> Value {
    let state = st();
    let mut devices: Vec<(&String, &Device)> = state.devices.iter().collect();
    // Connected first, then paired, then the strongest signal. Devices with no name are last.
    devices.sort_by_key(|(address, device)| {
        let named = !device.name.is_empty() && device.name.replace('-', ":") != **address;
        (!device.connected, !device.paired, !named, -(device.rssi.unwrap_or(-200)))
    });
    let mut reply = json!({
        "available": state.running,
        "controller": {
            "address": state.controller.address,
            "name": state.controller.name,
            "powered": state.controller.powered,
            "discovering": state.controller.discovering,
        },
        "scanning": state.scan_until.is_some(),
        "scan_left": state.scan_until.map(|deadline| deadline.saturating_duration_since(Instant::now()).as_secs()).unwrap_or(0),
        "devices": devices.iter().map(|(address, device)| device_json(address, device)).collect::<Vec<_>>(),
        "events": state.events.iter().map(|(time, message)| json!({"t": time, "msg": message})).collect::<Vec<_>>(),
        "dry_run": wbs_common::dry_run(),
    });
    if !state.reason.is_empty() {
        reply["reason"] = json!(state.reason);
    }
    reply
}

/// Gives the devices of the module (GET /api/plugins): the controller, then each paired or connected device (not each
/// device that a scan heard).
///
/// Why: the Tap lists each module's devices. The call is fast: it reads the state under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    devices_of(&st())
}

/// Gives the devices of a state. Why: `devices` and the tests use it.
fn devices_of(state: &State) -> Vec<wbs_plugin::Device> {
    use wbs_plugin::Device;
    let mut listed = vec![Device {
        id: "controller".into(),
        label: if state.controller.name.is_empty() { "BLUETOOTH".into() } else { state.controller.name.clone() },
        kind: "bluetooth-controller".into(),
        on: state.running && state.controller.powered,
        endpoints: vec!["/api/bluetooth".into()],
        extra: json!({"address": state.controller.address, "scanning": state.scan_until.is_some(), "devices": state.devices.len()}),
        ..Default::default()
    }];
    listed.extend(state.devices.iter().filter(|(_, device)| device.paired || device.connected).map(|(address, device)| {
        let device_value = device_json(address, device);
        Device {
            id: format!("bt-{address}"),
            label: device_value["name"].as_str().filter(|name| !name.is_empty()).unwrap_or(address).to_string(),
            kind: if device.audio { "bluetooth-audio".into() } else { "bluetooth-device".into() },
            on: device.connected,
            endpoints: vec![format!("/api/bluetooth#{address}")],
            extra: device_value,
            ..Default::default()
        }
    }));
    listed
}

/// Applies a POST /api/bluetooth: scan, power, or a device action. It gives the status.
///
/// Why: the keys on the face send it. Device actions run in order on their own thread, because pair and connect take
/// seconds.
pub fn control(body: &Map<String, Value>) -> Result<Value, String> {
    if let Some(on) = body.get("scan").and_then(Value::as_bool) {
        send(if on { "scan on" } else { "scan off" })?;
        let mut state = st();
        state.scan_until = on.then(|| Instant::now() + Duration::from_secs(SCAN_SECONDS));
        event(&mut state, if on { format!("scanning ({SCAN_SECONDS} s)") } else { "scan stopped".into() });
        drop(state);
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
    let address = body.get("address").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
    if !valid_mac(&address) {
        return Err("address must be a Bluetooth address (AA:BB:CC:DD:EE:FF)".into());
    }
    let action = body.get("action").and_then(Value::as_str).unwrap_or("");
    if wbs_common::dry_run() {
        return Err(format!("dry run: {action} {address} not sent"));
    }
    let device = st().devices.get(&address).cloned().unwrap_or_default();
    let commands: Vec<String> = match action {
        "connect" => {
            let mut steps = Vec::new();
            if !device.trusted {
                steps.push(format!("trust {address}"));
            }
            if !device.paired {
                steps.push(format!("pair {address}"));
            }
            steps.push(format!("connect {address}"));
            steps
        }
        "pair" => vec![format!("trust {address}"), format!("pair {address}")],
        "disconnect" => vec![format!("disconnect {address}")],
        "trust" => vec![format!("trust {address}")],
        "untrust" => vec![format!("untrust {address}")],
        "forget" => vec![format!("remove {address}")],
        _ => return Err(format!("unknown action '{action}' (connect, disconnect, pair, trust, untrust, forget)")),
    };
    {
        let mut state = st();
        if commands.iter().any(|command| command.starts_with("pair ")) {
            state.pair_pending = Some((address.clone(), Instant::now()));
        }
        let shown_name = if device.name.is_empty() { address.clone() } else { device.name.clone() };
        event(&mut state, format!("{action} {shown_name}"));
    }
    // Pair and connect take seconds: send them in order on another thread, not on the request thread.
    wbs_plugin::spawn_named("bluetooth-cmds", move || {
        for command in commands {
            if send(&command).is_err() {
                return;
            }
            let wait_seconds = if command.starts_with("pair ") { 8 } else if command.starts_with("connect ") { 2 } else { 0 };
            std::thread::sleep(Duration::from_millis(300 + wait_seconds * 1000));
        }
        let _ = send(&format!("info {address}"));
    });
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_the_controller_then_paired_ones() {
        let mut state = State::default();
        assert_eq!(devices_of(&state).iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["controller"]);
        state.devices.insert("AA:BB:CC:DD:EE:01".into(), Device { name: "Phones".into(), paired: true, audio: true, ..Default::default() });
        state.devices.insert("AA:BB:CC:DD:EE:02".into(), Device { name: "Nearby".into(), ..Default::default() });
        let listed = devices_of(&state);
        assert_eq!(listed.iter().map(|device| device.id.as_str()).collect::<Vec<_>>(), ["controller", "bt-AA:BB:CC:DD:EE:01"]);
        assert_eq!((listed[1].label.as_str(), listed[1].kind.as_str()), ("Phones", "bluetooth-audio"));
    }
}
