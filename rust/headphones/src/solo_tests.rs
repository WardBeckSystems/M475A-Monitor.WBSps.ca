// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The unit tests of solo.rs: SOLO ASSIGN at the start and from an older file, who may send a request, and the join of
//! MUTE and DIM.

use super::*;
use crate::{apply, parse_saved};
use wbs_rackio::listen::{SoloBy, ARMED_FILE, LISTEN_FILE};

fn object_from(text: &str) -> Map<String, Value> {
    serde_json::from_str(text).unwrap()
}

#[test]
fn the_start_is_direct_for_cue_and_off_for_an_output() {
    let mut settings = Settings::default();
    assert_eq!((assign_of(true, &settings), assign_of(false, &settings)), (SoloAssign::Direct, SoloAssign::Off));
    apply(&mut settings, &object_from(r#"{"solo_assign":"logic"}"#), true).unwrap();
    assert_eq!((assign_of(true, &settings), assign_of(false, &settings)), (SoloAssign::Logic, SoloAssign::Logic));
    assert!(apply(&mut settings, &object_from(r#"{"solo_assign":"on"}"#), true).is_err());
    assert!(apply(&mut settings, &object_from(r#"{"solo_assign":true}"#), true).is_err());
    assert_eq!(settings.solo_assign, Some(SoloAssign::Logic), "a bad value changes nothing");
}

#[test]
fn the_old_key_and_the_old_file_still_work() {
    let mut settings = Settings::default();
    apply(&mut settings, &object_from(r#"{"solo_in":true}"#), true).unwrap();
    assert_eq!(assign_of(false, &settings), SoloAssign::Direct);
    apply(&mut settings, &object_from(r#"{"solo_in":false}"#), true).unwrap();
    assert_eq!(assign_of(true, &settings), SoloAssign::Off);
    assert!(apply(&mut settings, &object_from(r#"{"solo_in":1}"#), true).is_err());
    let (old_file, _) = parse_saved(Some(&json!({"solo_in": false})));
    let (new_file, _) = parse_saved(Some(&json!({"solo_assign": "logic", "solo_in": false})));
    let (no_key, _) = parse_saved(Some(&json!({})));
    assert_eq!((old_file.solo_assign, new_file.solo_assign, no_key.solo_assign), (Some(SoloAssign::Off), Some(SoloAssign::Logic), None));
    let saved = crate::store::settings_json(&new_file);
    assert_eq!((saved["solo_assign"].as_str(), saved.get("solo_in")), (Some("logic"), None));
    assert_eq!(crate::store::settings_json(&no_key).get("solo_assign"), None, "a module that nobody set saves what it saved before");
}

#[test]
fn only_a_program_of_logic_may_send_a_request() {
    let body = object_from(r#"{"solo_control":"afl","solo_dim":true}"#);
    for client in ["xtm:studio#1", "tap", "logic", "logic:", "10.0.0.4"] {
        assert!(request_from(&body, client).is_err_and(|why| why.contains("LOGIC")), "{client}");
    }
    let request = request_from(&body, "logic:p1").unwrap();
    assert_eq!(request, SoloRequest { bus: Some(ListenBus::AfterFader), dim: true, mute: false, program: "p1".into() });
    assert_eq!(request_from(&object_from(r#"{"solo_control":"off"}"#), "logic:p1").unwrap().bus, None);
    for bad in [r#"{"solo_control":"solo"}"#, r#"{"solo_control":true}"#, r#"{"solo_control":"pfl","solo_mute":"yes"}"#] {
        assert!(request_from(&object_from(bad), "logic:p1").is_err(), "{bad}");
    }
    assert_eq!(key_from(&object_from(r#"{"solo_control":"pfl"}"#)).unwrap(), CUE_KEY);
    assert_eq!(key_from(&object_from(r#"{"sink":"alsa_output.one"}"#)).unwrap(), "alsa_output.one");
    assert!(key_from(&object_from(r#"{"sink":3}"#)).is_err());
}

#[test]
fn mute_and_dim_are_joined_and_the_operator_keeps_the_keys() {
    let asked = SoloNow { bus: None, by: SoloBy::Logic, dim: true, mute: true };
    let quiet = SoloNow { bus: None, by: SoloBy::Logic, dim: false, mute: false };
    let mut settings = Settings::default();
    let heard = joined(&settings, &asked);
    assert!(heard.mute && heard.dim && !settings.mute && !settings.dim, "the settings of the operator are not written");
    settings.dim = true;
    assert!(joined(&settings, &quiet).dim, "the trigger let go: the operator's own DIM stays");
    // An output: its own DIM is its volume already.
    assert_eq!(output_gain(&settings, &SoloNow { mute: false, ..asked }), 1.0, "DIM is not made twice");
    settings.dim = false;
    let dimmed = output_gain(&settings, &SoloNow { mute: false, ..asked });
    assert!((dimmed - 10f32.powf(settings.dim_decibels as f32 / 20.0)).abs() < 1e-6 && dimmed < 1.0);
    assert_eq!((output_gain(&settings, &asked), output_gain(&settings, &quiet)), (0.0, 1.0));
}

#[test]
fn the_status_says_who_decided_and_what_the_program_asked() {
    let folder = std::env::temp_dir().join(format!("wbs-m475a-solo-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(LISTEN_FILE), "wbs-faders-afl\n").unwrap();
    std::fs::write(folder.join(ARMED_FILE), "1\np1\n").unwrap();
    let mut watch = SoloWatch::new(&folder);
    watch.look();
    let request = SoloRequest { bus: Some(ListenBus::BeforeFader), dim: true, mute: false, program: "p1".into() };
    let by_logic = status(&watch, SoloAssign::Logic, Some(&request), None);
    assert_eq!(by_logic, json!({"control": "pfl", "heard": null, "by": "logic", "pfl": false, "afl": true, "dim": true, "mute": false}));
    let other = SoloRequest { program: "p2".into(), ..request.clone() };
    assert_eq!(status(&watch, SoloAssign::Logic, Some(&other), Some(&"afl".to_string()))["by"], "fallback", "p2 is not ARMED");
    let direct = status(&watch, SoloAssign::Direct, None, Some(&"afl".to_string()));
    assert_eq!((direct["by"].as_str(), direct["heard"].as_str(), direct["control"].is_null()), (Some("direct"), Some("afl"), true));
    assert_eq!(status(&watch, SoloAssign::Off, Some(&request), None)["by"], "off");
    std::fs::remove_dir_all(&folder).unwrap();
}
