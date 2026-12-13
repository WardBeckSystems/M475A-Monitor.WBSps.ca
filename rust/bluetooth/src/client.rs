// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The bluetoothctl client: the child process, its stdin, the commands, and the timer that stops a scan.
//!
//! Why a separate file: the child process and its threads are a different job from the state and the API (lib.rs)
//! and from the parser (parse.rs). lib.rs and parse.rs use `send`. lib.rs starts `client_loop` and `watch_loop`.

use super::parse::{clean, Parser};
use super::st;
use std::io::{Read, Write};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Gives the stdin of the bluetoothctl child (None while it does not run). Why: `send` writes to it.
pub(super) fn stdin() -> &'static Mutex<Option<ChildStdin>> {
    static I: OnceLock<Mutex<Option<ChildStdin>>> = OnceLock::new();
    I.get_or_init(|| Mutex::new(None))
}

/// Sends one command to bluetoothctl. While the Tap sleeps, it waits max. 3 s for the client to start.
///
/// Why: each action and each `info` request goes through the same stdin.
pub(super) fn send(cmd: &str) -> Result<(), String> {
    // While the Tap sleeps, bluetoothctl does not run (wbs_common::demand). The request wakes it: wait for it.
    let t0 = Instant::now();
    while stdin().lock().unwrap_or_else(|e| e.into_inner()).is_none() && st().reason.starts_with("asleep") && t0.elapsed() < Duration::from_secs(3) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let mut g = stdin().lock().unwrap_or_else(|e| e.into_inner());
    let w = g.as_mut().ok_or("Bluetooth is not running (no bluetoothctl / bluetoothd)")?;
    w.write_all(format!("{cmd}\n").as_bytes()).and_then(|_| w.flush()).map_err(|e| e.to_string())
}

/// Reads `bluetoothctl show` into the controller: its address, name, power and scan.
///
/// Why: the client reads it at the start and after a change of power.
pub(super) fn controller_show() {
    let Some(out) = wbs_common::run_cmd(&["bluetoothctl", "show"], Duration::from_secs(5)) else { return };
    let mut s = st();
    for l in out.lines() {
        let l = clean(l);
        if let Some(rest) = l.strip_prefix("Controller ") {
            s.controller.address = rest.split(' ').next().unwrap_or("").to_string();
        } else if let Some((k, v)) = l.trim().split_once(':') {
            match k {
                "Alias" => s.controller.name = v.trim().to_string(),
                "Powered" => s.controller.powered = v.trim() == "yes",
                "Discovering" => s.controller.discovering = v.trim() == "yes",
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
            Ok(c) => c,
            Err(e) => {
                let mut s = st();
                s.running = false;
                s.reason = format!("bluetoothctl: {e} (install bluez)");
                drop(s);
                std::thread::sleep(Duration::from_secs(30));
                continue;
            }
        };
        *stdin().lock().unwrap_or_else(|e| e.into_inner()) = child.stdin.take();
        {
            let mut s = st();
            s.running = true;
            s.reason.clear();
        }
        controller_show();
        let _ = send("devices");
        let mut out = child.stdout.take().expect("piped stdout");
        let mut parser = Parser::default();
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match out.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    while let Some(i) = buf.iter().position(|&b| b == b'\n') {
                        let line: Vec<u8> = buf.drain(..=i).collect();
                        parser.line(String::from_utf8_lossy(&line[..line.len() - 1]).as_ref());
                    }
                    if !buf.is_empty() && parser.prompt(&String::from_utf8_lossy(&buf)) {
                        buf.clear();
                    }
                }
            }
        }
        *stdin().lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = child.wait();
        let asleep = !wbs_common::demand::awake();
        {
            let mut s = st();
            s.running = false;
            s.reason = if asleep { "asleep: nothing wants the Tap".into() } else { "bluetoothctl exited (bluetoothd not running?)".into() };
            s.controller.discovering = false;
        }
        if !asleep {
            std::thread::sleep(Duration::from_secs(5));
        }
    }
}

/// Stops the scan when its time is up. Each 20 s, it asks again for the battery and the signal of the connected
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
            if stdin().lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                st().reason = "asleep: nothing wants the Tap".into();
                let _ = send("quit");
            }
            continue;
        }
        let expired = {
            let mut s = st();
            let e = s.scan_until.is_some_and(|t| Instant::now() >= t);
            if e {
                s.scan_until = None;
            }
            e
        };
        if expired {
            let _ = send("scan off");
        }
        if tick.is_multiple_of(20) {
            let connected: Vec<String> = st().devices.iter().filter(|(_, d)| d.connected).map(|(a, _)| a.clone()).collect();
            for a in connected {
                let _ = send(&format!("info {a}"));
            }
        }
    }
}
