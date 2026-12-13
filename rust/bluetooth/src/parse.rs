// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The parser of the bluetoothctl output: the lines, the events and the agent questions.
//!
//! Why a separate file: the text format of bluetoothctl is a different job from the child process (client.rs) and the
//! API (lib.rs). The tests check it alone. client.rs uses `clean` and `Parser`. lib.rs uses `valid_mac`.

use super::client::send;
use super::{event, st, Device};
use std::time::Duration;

/// Tells if `a` is a Bluetooth address (AA:BB:CC:DD:EE:FF). Why: the parser and the API check addresses.
pub(super) fn valid_mac(a: &str) -> bool {
    a.len() == 17 && a.split(':').count() == 6 && a.split(':').all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Removes the ANSI colour codes and the `[name]# ` prompts of bluetoothctl, and keeps the last `\r` segment.
///
/// Why: bluetoothctl writes for a terminal. The parser needs the plain text.
pub(super) fn clean(raw: &str) -> String {
    let mut out = String::new();
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if c == '\r' {
            out.clear();
            continue;
        }
        out.push(c);
    }
    let mut s = out.as_str();
    while s.starts_with('[') {
        match s.find("]# ") {
            Some(i) if !s[..i].contains(' ') || !s[1..i].starts_with(|c: char| c.is_ascii_uppercase() && s[1..i].len() <= 3) => s = &s[i + 3..],
            _ => break,
        }
    }
    s.trim_end().to_string()
}

/// Reads the number in parentheses: "0xffffffc1 (-63)" → -63. Why: bluetoothctl gives RSSI and battery this way.
fn paren_num(v: &str) -> Option<i64> {
    v.rsplit_once('(').and_then(|(_, r)| r.trim_end_matches(')').trim().parse().ok())
}

/// Sets one property of a device from a "Key: Value" line of bluetoothctl.
///
/// Why: the `info` blocks and the [CHG] events use the same keys.
fn set_prop(d: &mut Device, key: &str, val: &str) {
    let yes = val.trim() == "yes";
    match key {
        // A scan reports the LE twin of headphones as "LE_<name>". Keep the name of the paired device.
        "Name" if !(d.paired && val.trim().strip_prefix("LE_") == Some(d.name.as_str())) => d.name = val.trim().to_string(),
        "Alias" if d.name.is_empty() => d.name = val.trim().to_string(),
        "Icon" => {
            d.icon = val.trim().to_string();
            d.audio = d.icon.starts_with("audio") || d.audio;
        }
        "RSSI" => d.rssi = if val.contains("nil") { None } else { paren_num(val).or_else(|| val.trim().parse().ok()) },
        "Battery Percentage" => d.battery = paren_num(val),
        "Paired" => d.paired = yes,
        "Trusted" => d.trusted = yes,
        "Connected" => d.connected = yes,
        "UUID" if val.contains("Audio Sink") || val.contains("Headset") || val.contains("Handsfree") => d.audio = true,
        _ => {}
    }
}

/// The parser of the bluetoothctl output. It keeps one thing between lines: the device of the current `info` block.
#[derive(Default)]
pub(super) struct Parser {
    info: Option<String>,
}

impl Parser {
    /// Parses one complete line: an `info` block, a `devices` listing, or a [NEW] / [CHG] / [DEL] event.
    ///
    /// Why: the device list follows bluetoothctl live. A new device gets an `info` request.
    pub(super) fn line(&mut self, raw: &str) {
        let line = clean(raw);
        if line.is_empty() {
            return;
        }
        let mut s = st();
        // An info block: "Device MAC (public)", then "\tKey: Value" lines.
        if let Some(rest) = line.strip_prefix("Device ") {
            let mut p = rest.splitn(2, ' ');
            let mac = p.next().unwrap_or("").to_string();
            let tail = p.next().unwrap_or("");
            if valid_mac(&mac) {
                if tail == "(public)" || tail == "(random)" {
                    self.info = Some(mac.clone());
                    s.devices.entry(mac).or_default();
                } else {
                    // A `devices` listing: "Device MAC Name".
                    self.info = None;
                    let fresh = !s.devices.contains_key(&mac);
                    let d = s.devices.entry(mac.clone()).or_default();
                    if d.name.is_empty() {
                        d.name = tail.to_string();
                    }
                    if fresh {
                        drop(s);
                        let _ = send(&format!("info {mac}"));
                    }
                }
                return;
            }
        }
        if raw.starts_with('\t') || line.starts_with('\t') {
            if let Some(mac) = self.info.clone() {
                if let Some((k, v)) = line.trim_start().split_once(':') {
                    if let Some(d) = s.devices.get_mut(&mac) {
                        set_prop(d, k.trim(), v);
                    }
                }
            }
            return;
        }
        if line.starts_with("  ") {
            return; // A hex dump under ManufacturerData / ServiceData.
        }
        self.info = None;
        // [NEW] / [CHG] / [DEL] events.
        let Some((tag, rest)) = line.strip_prefix('[').and_then(|l| l.split_once("] ")) else {
            // Failures and successes both go to the event list.
            if ["Failed to", "not available", "org.bluez.Error", "Pairing successful", "Connection successful", "Successful disconnected"]
                .iter().any(|k| line.contains(k)) {
                event(&mut s, line);
            }
            return;
        };
        let mut p = rest.splitn(3, ' ');
        let (what, id, tail) = (p.next().unwrap_or(""), p.next().unwrap_or("").to_string(), p.next().unwrap_or(""));
        match (tag, what) {
            ("NEW", "Device") if valid_mac(&id) => {
                let fresh = !s.devices.contains_key(&id);
                let d = s.devices.entry(id.clone()).or_default();
                if d.name.is_empty() {
                    d.name = tail.to_string();
                }
                if fresh {
                    drop(s);
                    let _ = send(&format!("info {id}"));
                }
            }
            ("DEL", "Device") => {
                s.devices.remove(&id);
            }
            ("CHG", "Device") => {
                if let Some((k, v)) = tail.split_once(':') {
                    let (k, v) = (k.trim(), v.to_string());
                    let name = {
                        let d = s.devices.entry(id.clone()).or_default();
                        let was = d.connected;
                        set_prop(d, k, &v);
                        (k == "Connected" && was != d.connected).then(|| (d.name.clone(), d.connected))
                    };
                    if let Some((n, on)) = name {
                        event(&mut s, format!("{} {}", if n.is_empty() { &id } else { &n }, if on { "connected" } else { "disconnected" }));
                    }
                } else if tail.contains("RSSI is nil") {
                    if let Some(d) = s.devices.get_mut(&id) {
                        d.rssi = None;
                    }
                }
            }
            ("CHG", "Controller") => {
                if let Some((k, v)) = tail.split_once(':') {
                    let yes = v.trim() == "yes";
                    match k.trim() {
                        "Discovering" => s.controller.discovering = yes,
                        "Powered" => s.controller.powered = yes,
                        "Alias" | "Name" => s.controller.name = v.trim().to_string(),
                        _ => {}
                    }
                }
            }
            ("NEW", "Controller") => {
                s.controller.address = id;
            }
            _ => {}
        }
    }

    /// Answers an agent question at the end of an incomplete line: yes only while a pair asked by this Tap is pending
    /// (30 s). It gives true when it answered.
    ///
    /// Why: a device must not pair without a request from the user.
    pub(super) fn prompt(&mut self, partial: &str) -> bool {
        let line = clean(partial);
        if line.contains("(yes/no)") {
            let ok = st().pair_pending.as_ref().is_some_and(|(_, t)| t.elapsed() < Duration::from_secs(30));
            let _ = send(if ok { "yes" } else { "no" });
            let mut s = st();
            event(&mut s, format!("{}: {}", if ok { "accepted" } else { "refused (no pair asked for)" }, line.trim()));
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_prompts_and_colours() {
        assert_eq!(clean("\x1b[0;94m[WH-1000XM3]\x1b[0m# [\x1b[0;93mCHG\x1b[0m] Device CC:98:8B:E3:B6:B3 RSSI: 0xffffffc1 (-63)"),
            "[CHG] Device CC:98:8B:E3:B6:B3 RSSI: 0xffffffc1 (-63)");
        assert_eq!(clean("\x1b[0;94m[bluetooth]\x1b[0m# \x1b[C\x1b[CWH-1000XM3\rscan on"), "scan on");
        assert_eq!(clean("\x1b[0;94m[My Speaker]\x1b[0m# Discovery started"), "Discovery started");
        assert_eq!(clean("[NEW] Device 73:47:94:41:6B:1F 73-47-94-41-6B-1F"), "[NEW] Device 73:47:94:41:6B:1F 73-47-94-41-6B-1F");
    }

    #[test]
    fn reads_numbers_and_macs() {
        assert_eq!(paren_num("0xffffffc1 (-63)"), Some(-63));
        assert_eq!(paren_num(" 0x5a (90)"), Some(90));
        assert!(valid_mac("CC:98:8B:E3:B6:B3"));
        assert!(!valid_mac("CC:98:8B:E3:B6"));
        let mut d = Device::default();
        set_prop(&mut d, "Icon", " audio-headset");
        set_prop(&mut d, "Connected", " yes");
        assert!(d.audio && d.connected);
    }
}
