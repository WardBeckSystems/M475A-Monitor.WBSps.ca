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
    vec![
        Parameter::number(MODULE, "headphones/level", "M475A CUE/HP · LEVEL", 0.0, 1.0, "", 0.01).read(ENDPOINT, "/level").write(ENDPOINT, r#"{"level": $v}"#),
        Parameter::number(MODULE, "headphones/ceiling", "M475A CUE/HP · CEILING", crate::CEILING_MINIMUM, crate::CEILING_MAXIMUM, "dB", 0.5).read(ENDPOINT, "/ceiling_db").write(ENDPOINT, r#"{"ceiling_db": $v}"#),
        Parameter::options(MODULE, "headphones/input", "M475A CUE/HP · INPUT", &buses).read(ENDPOINT, "/source").write(ENDPOINT, r#"{"source": $v}"#),
        Parameter::boolean(MODULE, "headphones/follow", "M475A CUE/HP · FOLLOW").read(ENDPOINT, "/follow").write(ENDPOINT, r#"{"follow": $v}"#),
        Parameter::boolean(MODULE, "headphones/mute", "M475A CUE/HP · MUTE").read(ENDPOINT, "/mute").write(ENDPOINT, r#"{"mute": $v}"#),
        Parameter::boolean(MODULE, "headphones/mono", "M475A CUE/HP · MONO").read(ENDPOINT, "/mono").write(ENDPOINT, r#"{"mono": $v}"#),
        Parameter::boolean(MODULE, "headphones/dim", "M475A CUE/HP · DIM").read(ENDPOINT, "/dim").write(ENDPOINT, r#"{"dim": $v}"#),
        Parameter::boolean(MODULE, "headphones/solo_in", "M475A CUE/HP · SOLO IN").read(ENDPOINT, "/solo_in").write(ENDPOINT, r#"{"solo_in": $v}"#),
        Parameter::boolean(MODULE, "headphones/soft_start", "MONITOR OVERLOAD PROTECTION").read(ENDPOINT, "/soft_start").write(ENDPOINT, r#"{"soft_start": $v}"#),
        Parameter::number(MODULE, "headphones/dim_depth", "M475A CUE/HP · DIM DEPTH", crate::DIM_MINIMUM, crate::DIM_MAXIMUM, "dB", 1.0).read(ENDPOINT, "/dim_db").write(ENDPOINT, r#"{"dim_db": $v}"#),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let status = crate::status();
        for parameter in super::params() {
            let (_, pointer) = parameter.get.as_ref().unwrap();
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
            parameter.body(&probe).unwrap_or_else(|error| panic!("{error}"));
        }
    }
}
