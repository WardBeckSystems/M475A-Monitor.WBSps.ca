// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The parser of the bluetoothctl output: the lines, the events and the agent questions.
//!
//! Why a separate file: the text format of bluetoothctl is a different job from the child process (client.rs) and the
//! API (Application Programming Interface, lib.rs). The tests check it alone. client.rs uses `clean` and `Parser`. lib.rs uses `valid_mac`.

use super::client::send;
use super::{event, st, Device, State};
use std::time::Duration;

/// Tells if `address` is a Bluetooth address (AA:BB:CC:DD:EE:FF). Why: the parser and the API check addresses.
pub(super) fn valid_mac(address: &str) -> bool {
    address.len() == 17 && address.split(':').count() == 6 && address.split(':').all(|part| part.len() == 2 && part.chars().all(|character| character.is_ascii_hexdigit()))
}

/// Removes the ANSI (American National Standards Institute) colour codes and the `[name]# ` prompts of bluetoothctl, and keeps the last `\r` segment.
///
/// Why: bluetoothctl writes for a terminal. The parser needs the plain text.
pub(super) fn clean(raw: &str) -> String {
    let mut out = String::new();
    let mut characters = raw.chars().peekable();
    while let Some(character) = characters.next() {
        if character == '\x1b' {
            if characters.peek() == Some(&'[') {
                characters.next();
                for escape_character in characters.by_ref() {
                    if escape_character.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if character == '\r' {
            out.clear();
            continue;
        }
        out.push(character);
    }
    let mut text = out.as_str();
    while text.starts_with('[') {
        match text.find("]# ") {
            Some(prompt_end) if !text[..prompt_end].contains(' ') || !text[1..prompt_end].starts_with(|first: char| first.is_ascii_uppercase() && text[1..prompt_end].len() <= 3) => text = &text[prompt_end + 3..],
            _ => break,
        }
    }
    text.trim_end().to_string()
}

/// Reads the number in parentheses: "0xffffffc1 (-63)" → -63. Why: bluetoothctl gives RSSI (Received Signal Strength
/// Indicator) and battery this way.
fn parenthesis_number(value: &str) -> Option<i64> {
    value.rsplit_once('(').and_then(|(_, inside)| inside.trim_end_matches(')').trim().parse().ok())
}

/// Sets one property of a device from a "Key: Value" line of bluetoothctl.
///
/// Why: the `info` blocks and the `[CHG]` (change) events use the same keys.
fn set_property(device: &mut Device, key: &str, value: &str) {
    let yes = value.trim() == "yes";
    match key {
        // A scan reports the LE (Low Energy) twin of headphones as "LE_<name>". Keep the name of the paired device.
        "Name" if !(device.paired && value.trim().strip_prefix("LE_") == Some(device.name.as_str())) => device.name = value.trim().to_string(),
        "Alias" if device.name.is_empty() => device.name = value.trim().to_string(),
        "Icon" => {
            device.icon = value.trim().to_string();
            device.audio = device.icon.starts_with("audio") || device.audio;
        }
        "RSSI" => device.rssi = if value.contains("nil") { None } else { parenthesis_number(value).or_else(|| value.trim().parse().ok()) },
        "Battery Percentage" => device.battery = parenthesis_number(value),
        "Paired" => device.paired = yes,
        "Trusted" => device.trusted = yes,
        "Connected" => device.connected = yes,
        "UUID" if value.contains("Audio Sink") || value.contains("Headset") || value.contains("Handsfree") => device.audio = true,
        _ => {}
    }
}

/// The parser of the bluetoothctl output. It keeps one thing between lines: the device of the current `info` block.
#[derive(Default)]
pub(super) struct Parser {
    information_block_device: Option<String>,
}

impl Parser {
    /// Parses one complete line: an `info` block, a `devices` listing, or a `[NEW]` / `[CHG]` (change) / `[DEL]` (delete) event.
    ///
    /// Why: the device list follows bluetoothctl live. A new device gets an `info` request.
    pub(super) fn line(&mut self, raw: &str) {
        let line = clean(raw);
        if line.is_empty() {
            return;
        }
        let mut state = st();
        // An `info` block: "Device MAC (public)", then "\tKey: Value" lines.
        if let Some(rest) = line.strip_prefix("Device ") {
            let mut parts = rest.splitn(2, ' ');
            let mac = parts.next().unwrap_or("").to_string();
            let tail = parts.next().unwrap_or("");
            if valid_mac(&mac) {
                if tail == "(public)" || tail == "(random)" {
                    self.information_block_device = Some(mac.clone());
                    state.devices.entry(mac).or_default();
                } else {
                    // A `devices` listing: "Device MAC Name".
                    self.information_block_device = None;
                    let fresh = !state.devices.contains_key(&mac);
                    let device = state.devices.entry(mac.clone()).or_default();
                    if device.name.is_empty() {
                        device.name = tail.to_string();
                    }
                    if fresh {
                        drop(state);
                        let _ = send(&format!("info {mac}"));
                    }
                }
                return;
            }
        }
        if raw.starts_with('\t') || line.starts_with('\t') {
            if let Some(mac) = self.information_block_device.clone() {
                if let Some((key, value)) = line.trim_start().split_once(':') {
                    if let Some(device) = state.devices.get_mut(&mac) {
                        set_property(device, key.trim(), value);
                    }
                }
            }
            return;
        }
        if line.starts_with("  ") {
            return; // A hexadecimal dump under ManufacturerData / ServiceData.
        }
        self.information_block_device = None;
        // `[NEW]` / `[CHG]` (change) / `[DEL]` (delete) events.
        let Some((tag, rest)) = line.strip_prefix('[').and_then(|tagged| tagged.split_once("] ")) else {
            // The pair that was asked for has its result: no other device can use the yes of it.
            if ["Pairing successful", "Failed to pair"].iter().any(|phrase| line.contains(phrase)) {
                state.pair_pending = None;
            }
            // Failures and successes both go to the event list.
            if ["Failed to", "not available", "org.bluez.Error", "Pairing successful", "Connection successful", "Successful disconnected"]
                .iter().any(|phrase| line.contains(phrase)) {
                event(&mut state, line);
            }
            return;
        };
        let mut parts = rest.splitn(3, ' ');
        let (what, id, tail) = (parts.next().unwrap_or(""), parts.next().unwrap_or("").to_string(), parts.next().unwrap_or(""));
        match (tag, what) {
            ("NEW", "Device") if valid_mac(&id) => {
                let fresh = !state.devices.contains_key(&id);
                let device = state.devices.entry(id.clone()).or_default();
                if device.name.is_empty() {
                    device.name = tail.to_string();
                }
                if fresh {
                    drop(state);
                    let _ = send(&format!("info {id}"));
                }
            }
            ("DEL", "Device") => {
                state.devices.remove(&id);
            }
            ("CHG", "Device") => {
                if let Some((key, value)) = tail.split_once(':') {
                    let (key, value) = (key.trim(), value.to_string());
                    let name = {
                        let device = state.devices.entry(id.clone()).or_default();
                        let was = device.connected;
                        set_property(device, key, &value);
                        (key == "Connected" && was != device.connected).then(|| (device.name.clone(), device.connected))
                    };
                    if let Some((device_name, on)) = name {
                        event(&mut state, format!("{} {}", if device_name.is_empty() { &id } else { &device_name }, if on { "connected" } else { "disconnected" }));
                    }
                } else if tail.contains("RSSI is nil") {
                    if let Some(device) = state.devices.get_mut(&id) {
                        device.rssi = None;
                    }
                }
            }
            ("CHG", "Controller") => {
                if let Some((key, value)) = tail.split_once(':') {
                    let yes = value.trim() == "yes";
                    match key.trim() {
                        "Discovering" => state.controller.discovering = yes,
                        "Powered" => state.controller.powered = yes,
                        "Alias" | "Name" => state.controller.name = value.trim().to_string(),
                        _ => {}
                    }
                }
            }
            ("NEW", "Controller") => {
                state.controller.address = id;
            }
            _ => {}
        }
    }

    /// Answers an agent question at the end of an incomplete line: yes only while a pair asked by this Tap is pending
    /// (30 seconds), only when the question can be from no other device than the chosen one, and once for each
    /// request. It gives true when it answered.
    ///
    /// Why: a device must not pair without a request from the user. The question does not name the device, but a
    /// device is connected before it asks (bluetoothctl writes `Connected: yes` first): the chosen one must be
    /// connected, and no other device that is not paired yet.
    pub(super) fn prompt(&mut self, partial: &str) -> bool {
        let line = clean(partial);
        if line.contains("(yes/no)") {
            let verdict = pair_verdict(&mut st());
            let _ = send(if verdict == ACCEPTED { "yes" } else { "no" });
            let mut state = st();
            event(&mut state, format!("{verdict}: {}", line.trim()));
            return true;
        }
        false
    }
}

/// The verdict of a pair question that gets a yes.
const ACCEPTED: &str = "accepted";

/// Gives the verdict of a pair question that comes now: `ACCEPTED`, or why it is refused. A yes uses up the request of
/// the user; a refused question of another device does not.
fn pair_verdict(state: &mut State) -> &'static str {
    let Some((chosen, _)) = state.pair_pending.clone().filter(|(_, asked_at)| asked_at.elapsed() < Duration::from_secs(30)) else {
        state.pair_pending = None;
        return "refused (no pair asked for)";
    };
    if !state.devices.get(&chosen).is_some_and(|device| device.connected) {
        return "refused (not from the chosen device)";
    }
    if state.devices.iter().any(|(address, device)| *address != chosen && device.connected && !device.paired) {
        return "refused (another device is connected: disconnect it, then pair again)";
    }
    state.pair_pending = None;
    ACCEPTED
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn cleans_prompts_and_colours() {
        assert_eq!(clean("\x1b[0;94m[WH-1000XM3]\x1b[0m# [\x1b[0;93mCHG\x1b[0m] Device CC:98:8B:E3:B6:B3 RSSI: 0xffffffc1 (-63)"),
            "[CHG] Device CC:98:8B:E3:B6:B3 RSSI: 0xffffffc1 (-63)");
        assert_eq!(clean("\x1b[0;94m[bluetooth]\x1b[0m# \x1b[C\x1b[CWH-1000XM3\rscan on"), "scan on");
        assert_eq!(clean("\x1b[0;94m[My Speaker]\x1b[0m# Discovery started"), "Discovery started");
        assert_eq!(clean("[NEW] Device 73:47:94:41:6B:1F 73-47-94-41-6B-1F"), "[NEW] Device 73:47:94:41:6B:1F 73-47-94-41-6B-1F");
    }

    /// One request of the user gives one yes, to the chosen device only, and none after the pair has its result.
    #[test]
    fn a_pair_that_was_asked_for_is_accepted_once() {
        let last = || st().events.back().map(|(_, message)| message.clone()).unwrap_or_default();
        let ask = |parser: &mut Parser| {
            assert!(parser.prompt("[agent] Confirm passkey 123456 (yes/no): "));
            last().starts_with("accepted")
        };
        let mut parser = Parser::default();
        assert!(!ask(&mut parser), "no pair was asked for");
        st().pair_pending = Some(("CC:98:8B:E3:B6:B3".into(), Instant::now()));
        parser.line("[NEW] Device 73:47:94:41:6B:1F Another");
        parser.line("[CHG] Device 73:47:94:41:6B:1F Connected: yes");
        assert!(!ask(&mut parser), "the chosen device is not connected: the question is from another one");
        parser.line("[NEW] Device CC:98:8B:E3:B6:B3 WH-1000XM3");
        parser.line("[CHG] Device CC:98:8B:E3:B6:B3 Connected: yes");
        assert!(!ask(&mut parser), "two devices can have asked");
        parser.line("[CHG] Device 73:47:94:41:6B:1F Connected: no");
        assert!(ask(&mut parser));
        assert!(!ask(&mut parser), "the second question can be from another device");
        for result in ["Pairing successful", "Failed to pair: org.bluez.Error.AuthenticationFailed"] {
            st().pair_pending = Some(("CC:98:8B:E3:B6:B3".into(), Instant::now()));
            parser.line(result);
            assert!(!ask(&mut parser), "{result}");
        }
    }

    #[test]
    fn reads_numbers_and_macs() {
        assert_eq!(parenthesis_number("0xffffffc1 (-63)"), Some(-63));
        assert_eq!(parenthesis_number(" 0x5a (90)"), Some(90));
        assert!(valid_mac("CC:98:8B:E3:B6:B3"));
        assert!(!valid_mac("CC:98:8B:E3:B6"));
        let mut device = Device::default();
        set_property(&mut device, "Icon", " audio-headset");
        set_property(&mut device, "Connected", " yes");
        assert!(device.audio && device.connected);
    }
}
