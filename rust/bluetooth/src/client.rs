// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The bluetoothctl client: the child process, its stdin, the commands, and the timer that stops a scan.
//!
//! Why a separate file: the child process and its threads are a different job from the state and the API (Application Programming Interface, lib.rs)
//! and from the parser (parse.rs). lib.rs and parse.rs use `send`. lib.rs starts `client_loop` and `watch_loop`.

use super::parse::{clean, Parser};
use super::st;
use std::io::{Read, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Gives the stdin of the bluetoothctl child (None while it does not run). Why: `send` writes to it.
pub(super) fn stdin() -> &'static Mutex<Option<ChildStdin>> {
    static CHILD_INPUT: OnceLock<Mutex<Option<ChildStdin>>> = OnceLock::new();
    CHILD_INPUT.get_or_init(|| Mutex::new(None))
}

/// Sends one command to bluetoothctl. While the Tap sleeps, it waits at most 3 seconds for the client to start.
///
/// Why: each action and each `info` request goes through the same stdin.
pub(super) fn send(command: &str) -> Result<(), String> {
    // While the Tap sleeps, bluetoothctl does not run (wbs_common::demand). The request wakes it: wait for it.
    let wait_start = Instant::now();
    while stdin().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).is_none() && st().reason.starts_with("asleep") && wait_start.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut input_guard = stdin().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let writer = input_guard.as_mut().ok_or("Bluetooth is not running (no bluetoothctl / bluetoothd)")?;
    writer.write_all(format!("{command}\n").as_bytes()).and_then(|_| writer.flush()).map_err(|write_error| write_error.to_string())
}

/// Reads `bluetoothctl show` into the controller: its address, name, power and scan.
///
/// Why: the client reads it at the start and after a change of power.
pub(super) fn controller_show() {
    let Some(out) = wbs_common::run_command(&["bluetoothctl", "show"], Duration::from_secs(5)) else { return };
    let mut state = st();
    for raw_line in out.lines() {
        let line = clean(raw_line);
        if let Some(rest) = line.strip_prefix("Controller ") {
            state.controller.address = rest.split(' ').next().unwrap_or("").to_string();
        } else if let Some((key, value)) = line.trim().split_once(':') {
            match key {
                "Alias" => state.controller.name = value.trim().to_string(),
                "Powered" => state.controller.powered = value.trim() == "yes",
                "Discovering" => state.controller.discovering = value.trim() == "yes",
                _ => {}
            }
        }
    }
}

/// Runs bluetoothctl and parses its output until it exits, then starts it again. While the Tap sleeps, it waits.
///
/// Why: the device list must stay live while bluetoothd restarts or the Tap sleeps.
pub(super) fn client_loop() {
    loop {
        if wbs_common::is_shutting_down() {
            return;
        }
        // No bluetoothctl while nothing wants the Tap (wbs_common::demand).
        if wbs_common::demand::wait_awake() {
            continue;
        }
        let child = Command::new("bluetoothctl").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let mut child = match child {
            Ok(started) => started,
            Err(spawn_error) => {
                let mut state = st();
                state.running = false;
                state.reason = format!("bluetoothctl: {spawn_error} (install bluez)");
                drop(state);
                std::thread::sleep(Duration::from_secs(30));
                continue;
            }
        };
        *stdin().lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = child.stdin.take();
        {
            let mut state = st();
            state.running = true;
            state.reason.clear();
        }
        controller_show();
        let _ = send("devices");
        let mut out = child.stdout.take().expect("piped stdout");
        let mut parser = Parser::default();
        let mut pending: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match out.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(byte_count) => {
                    pending.extend_from_slice(&chunk[..byte_count]);
                    while let Some(newline_index) = pending.iter().position(|&byte| byte == b'\n') {
                        let line: Vec<u8> = pending.drain(..=newline_index).collect();
                        parser.line(String::from_utf8_lossy(&line[..line.len() - 1]).as_ref());
                    }
                    if !pending.is_empty() && parser.prompt(&String::from_utf8_lossy(&pending)) {
                        pending.clear();
                    }
                }
            }
        }
        *stdin().lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        let _ = child.wait();
        let asleep = !wbs_common::demand::awake();
        {
            let mut state = st();
            state.running = false;
            state.reason = if asleep { "asleep: nothing wants the Tap".into() } else { "bluetoothctl exited (bluetoothd not running?)".into() };
            state.controller.discovering = false;
        }
        if !asleep {
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}

/// Stops the scan when its time is up. Every 20 seconds, it asks again for the battery and the signal of the connected
/// devices. While the Tap sleeps, it stops bluetoothctl.
///
/// Why: a scan must not run for ever, and the face shows the battery and the signal.
pub(super) fn watch_loop() {
    let mut tick = 0u64;
    while !wbs_common::is_shutting_down() {
        std::thread::sleep(Duration::from_secs(1));
        tick += 1;
        // While the Tap sleeps (wbs_common::demand), bluetoothctl stops. client_loop starts it again on a request.
        if !wbs_common::demand::awake() {
            if stdin().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).is_some() {
                st().reason = "asleep: nothing wants the Tap".into();
                let _ = send("quit");
            }
            continue;
        }
        let expired = {
            let mut state = st();
            let time_is_up = state.scan_until.is_some_and(|deadline| Instant::now() >= deadline);
            if time_is_up {
                state.scan_until = None;
            }
            time_is_up
        };
        if expired {
            let _ = send("scan off");
        }
        if tick.is_multiple_of(20) {
            let connected: Vec<String> = st().devices.iter().filter(|(_, device)| device.connected).map(|(address, _)| address.clone()).collect();
            for address in connected {
                let _ = send(&format!("info {address}"));
            }
        }
    }
}
