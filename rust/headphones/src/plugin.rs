// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin that connects the M475As to the Tap host: the route /api/headphones, the devices, the watcher, the
//! parameters, and the headphones service (which buses the M475As listen to, for the hardware grid).
//!
//! Why a separate file: the host contract (wbs_plugin) is a different job from the M475As (lib.rs). lib.rs
//! re-exports `plug`, which the Tap host calls when it starts.

use serde_json::json;
use wbs_common::state_lock;
use wbs_plugin::{json_reply, services, Plugin, Reply, RouteResult};

/// The plugin of the M475As. Why: the host routes /api/headphones and asks the headphones service through it.
struct Headphones;

impl Plugin for Headphones {
    wbs_plugin::endpoints!();
    /// Gives the plugin's name, "headphones". Why: the host lists and logs the plugin by this name.
    fn name(&self) -> &'static str {
        "headphones"
    }
    /// Gives the Cue/HP M475A and each output's M475A as devices. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    /// Starts the watcher of the headphones and the hardware outputs. Why: the host starts each plugin.
    fn start(&self) {
        crate::start();
    }
    /// Answers GET /api/headphones. Why: the face polls this path.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        match path {
            // The headphones on Cue/HP, the outputs, the knobs and the ceilings.
            "/api/headphones" => Some(Ok(json_reply(&crate::status()))),
            _ => None,
        }
    }
    /// Applies a POST /api/headphones. Why: the face and the parameters set the M475As through this path.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        if path == "/api/headphones" {
            // {"level": 0-1, "ceiling_db": -24…0, "follow": boolean}. With "sink": that hardware output's own M475A.
            // It can take over a hardware output link, so it holds the graph lock, as /api/hw does.
            return Some(wbs_plugin::reply::loads_object(body).map(|data| {
                let outcome = {
                    let _graph_guard = data.contains_key("sink").then(state_lock);
                    crate::set(&data)
                };
                match outcome {
                Ok(reply) => json_reply(&reply),
                Err(error) => Reply::Json(400, json!({"error": error}).to_string().into_bytes()),
                }
            }));
        }
        None
    }
}

/// The headphones service. Why: the hardware grid asks which buses the M475As listen to.
impl services::Headphones for Headphones {
    /// Tells if an output's M475A listens to `bus`.
    fn feeds_from(&self, bus: &str) -> bool {
        crate::feeds_from(bus)
    }
}

/// Plugs the M475As into the host: the plugin, the parameters and the headphones service.
///
/// Why: the Tap host calls it when it starts.
pub fn plug() {
    wbs_plugin::register(&Headphones);
    wbs_plugin::params::declare(params());
    services::provide_headphones(Box::new(Headphones));
}

/// Gives the parameters of the Cue/HP M475A for the registry (`wbs_plugin::params`: IS-07, IS-12, the API (Application
/// Programming Interface) card, LOGIC).
///
/// Why: other control systems must set Cue/HP without the face. The M475As of the outputs come and go with their
/// sound cards, so they are not declared.
pub fn params() -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    const MODULE: &str = "headphones";
    const ENDPOINT: &str = "/api/headphones";
    let buses: Vec<&str> = crate::SOURCES.iter().map(|(bus, _)| *bus).collect();
    const HEAR: [&str; 5] = ["input", "1", "2", "3", "4"];
    let mut listed = vec![
        Parameter::number(MODULE, "headphones/level", "M475A CUE/HP · LEVEL", 0.0, 1.0, "", 0.01).read(ENDPOINT, "/level").write(ENDPOINT, r#"{"level": $v}"#),
        Parameter::number(MODULE, "headphones/ceiling", "M475A CUE/HP · CEILING", crate::CEILING_MINIMUM, crate::CEILING_MAXIMUM, "dB", 0.5).read(ENDPOINT, "/ceiling_db").write(ENDPOINT, r#"{"ceiling_db": $v}"#),
        Parameter::options(MODULE, "headphones/input", "M475A CUE/HP · INPUT", &buses).read(ENDPOINT, "/source").write(ENDPOINT, r#"{"source": $v}"#),
        Parameter::boolean(MODULE, "headphones/follow", "M475A CUE/HP · FOLLOW").read(ENDPOINT, "/follow").write(ENDPOINT, r#"{"follow": $v}"#),
        Parameter::boolean(MODULE, "headphones/mute", "M475A CUE/HP · MUTE").read(ENDPOINT, "/mute").write(ENDPOINT, r#"{"mute": $v}"#),
        Parameter::boolean(MODULE, "headphones/mono", "M475A CUE/HP · MONO").read(ENDPOINT, "/mono").write(ENDPOINT, r#"{"mono": $v}"#),
        Parameter::boolean(MODULE, "headphones/dim", "M475A CUE/HP · DIM").read(ENDPOINT, "/dim").write(ENDPOINT, r#"{"dim": $v}"#),
        Parameter::boolean(MODULE, "headphones/solo_in", "M475A CUE/HP · SOLO IN").read(ENDPOINT, "/solo_in").write(ENDPOINT, r#"{"solo_in": $v}"#),
        Parameter::boolean(MODULE, "headphones/soft_start", "MONITOR OVERLOAD PROTECTION").read(ENDPOINT, "/soft_start").write(ENDPOINT, r#"{"soft_start": $v}"#),
        Parameter::options(MODULE, "headphones/preselect", "M475A CUE/HP · HEAR", &HEAR).read(ENDPOINT, "/hear").write(ENDPOINT, r#"{"preselect": $v}"#),
        Parameter::boolean(MODULE, "headphones/cut_left", "M475A CUE/HP · CUT L").read(ENDPOINT, "/cut_left").write(ENDPOINT, r#"{"cut_left": $v}"#),
        Parameter::boolean(MODULE, "headphones/cut_right", "M475A CUE/HP · CUT R").read(ENDPOINT, "/cut_right").write(ENDPOINT, r#"{"cut_right": $v}"#),
        Parameter::boolean(MODULE, "headphones/invert_right", "M475A CUE/HP · POLARITY OF RIGHT").read(ENDPOINT, "/invert_right").write(ENDPOINT, r#"{"invert_right": $v}"#),
        // Read only: MONO or one of the checks is on. NORMAL clears them on each M475A.
        Parameter::boolean(MODULE, "headphones/checks", "M475A CUE/HP · A CHECK IS ON").read(ENDPOINT, "/checks"),
        Parameter::action(MODULE, "headphones/normal", "M475A · NORMAL (CLEAR EACH CHECK)").write(ENDPOINT, r#"{"normal": "all"}"#),
        Parameter::number(MODULE, "headphones/dim_depth", "M475A CUE/HP · DIM DEPTH", crate::DIM_MINIMUM, crate::DIM_MAXIMUM, "dB", 1.0).read(ENDPOINT, "/dim_db").write(ENDPOINT, r#"{"dim_db": $v}"#),
    ];
    listed.extend(control_room_parameters(MODULE, ENDPOINT, &HEAR));
    // New parameters go here, at the end: NMOS (Networked Media Open Specifications) IS-12 numbers them in this order.
    // The solo input (solo.rs, XTM (Ward-Beck XTM console) issue 452). SOLO ASSIGN is a setting; the other two are
    // read-only: what a LOGIC program asked, and who decided what is heard.
    listed.push(Parameter::options(MODULE, "headphones/solo_assign", "M475A CUE/HP · SOLO ASSIGN", &["off", "direct", "logic"]).read(ENDPOINT, "/solo_assign").write(ENDPOINT, r#"{"solo_assign": $v}"#));
    listed.push(Parameter::options(MODULE, "headphones/solo_control", "M475A CUE/HP · SOLO CONTROL", &["off", "pfl", "afl"]).read(ENDPOINT, "/solo/control"));
    listed.push(Parameter::options(MODULE, "headphones/solo_by", "M475A CUE/HP · SOLO BY", &["off", "direct", "logic", "fallback"]).read(ENDPOINT, "/solo/by"));
    listed
}

/// Gives the parameters of the control room (`headphones/control_room/…`): which pair of loudspeakers plays, the
/// level, MUTE, DIM, MONO, the pre-select, the checks and the two trims.
///
/// Why: the control room is always declared, also before its loudspeakers are picked (a set then gives the Tap's
/// refusal in words). The outputs themselves come and go, so they are picked on the face, not by a parameter.
fn control_room_parameters(module: &'static str, endpoint: &str, hear: &[&str]) -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    let write = |key: &str| format!(r#"{{"control_room": {{"{key}": $v}}}}"#);
    let read = |key: &str| format!("/control_room/{key}");
    let flag = |word: &str, label: &str, key: &str| Parameter::boolean(module, format!("headphones/control_room/{word}"), format!("CONTROL ROOM · {label}")).read(endpoint, read(key)).write(endpoint, write(key));
    vec![
        Parameter::options(module, "headphones/control_room/loudspeaker", "CONTROL ROOM · LOUDSPEAKERS", &crate::control_room::PLACES).read(endpoint, read("playing")).write(endpoint, write("playing")).on_air(),
        Parameter::number(module, "headphones/control_room/level", "CONTROL ROOM · LEVEL", 0.0, 1.0, "", 0.01).read(endpoint, read("level")).write(endpoint, write("level")),
        flag("mute", "MUTE", "mute"),
        flag("dim", "DIM", "dim"),
        flag("mono", "MONO", "mono"),
        Parameter::options(module, "headphones/control_room/preselect", "CONTROL ROOM · HEAR", hear).read(endpoint, read("hear")).write(endpoint, write("preselect")),
        flag("cut_left", "CUT L", "cut_left"),
        flag("cut_right", "CUT R", "cut_right"),
        flag("invert_right", "POLARITY OF RIGHT", "invert_right"),
        Parameter::boolean(module, "headphones/control_room/checks", "CONTROL ROOM · A CHECK IS ON").read(endpoint, read("checks")),
        Parameter::number(module, "headphones/control_room/trim_a", "CONTROL ROOM · TRIM A", crate::TRIM_MINIMUM, crate::TRIM_MAXIMUM, "dB", 0.5).read(endpoint, read("trim_a_db")).write(endpoint, write("trim_a_db")),
        Parameter::number(module, "headphones/control_room/trim_b", "CONTROL ROOM · TRIM B", crate::TRIM_MINIMUM, crate::TRIM_MAXIMUM, "dB", 0.5).read(endpoint, read("trim_b_db")).write(endpoint, write("trim_b_db")),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let status = crate::status();
        for parameter in super::params() {
            // NORMAL is an action: it has a body and no value.
            let Some((_, pointer)) = parameter.get.as_ref() else {
                assert_eq!(parameter.path, "headphones/normal");
                continue;
            };
            assert!(status.pointer(pointer).is_some(), "{} reads nothing at {pointer}", parameter.path);
            let probe = match &parameter.kind {
                wbs_plugin::params::Kind::Enum(options) => serde_json::json!(options[0]),
                _ => serde_json::json!(0),
            };
            if parameter.path == "headphones/dim_depth" {
                let depth = status.pointer(pointer).and_then(serde_json::Value::as_f64).expect("the depth is a number");
                assert!((crate::DIM_MINIMUM..=crate::DIM_MAXIMUM).contains(&depth), "the depth {depth} is in its range");
                assert_eq!(parameter.body(&serde_json::json!(-15)).map(|(_, body)| body["dim_db"].as_f64()), Ok(Some(-15.0)));
            }
            if parameter.set.is_some() {
                parameter.body(&probe).unwrap_or_else(|error| panic!("{error}"));
            }
        }
    }
}
