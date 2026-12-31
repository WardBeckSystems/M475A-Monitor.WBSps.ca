// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin that connects Bluetooth to the Tap host: the route /api/bluetooth, the devices and the start of the
//! BlueZ client.
//!
//! Why a separate file: the host contract (wbs_plugin) is a different job from the module (lib.rs). lib.rs
//! re-exports `plug`, which the Tap host calls when it starts.

use wbs_plugin::reply::loads_object;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The Bluetooth plugin. Why: the host routes /api/bluetooth through it.
struct Bluetooth;

impl Plugin for Bluetooth {
    wbs_plugin::endpoints!();
    /// Gives the plugin's name, "bluetooth". Why: the host lists and logs the plugin by this name.
    fn name(&self) -> &'static str {
        "bluetooth"
    }
    /// Gives the controller and the paired devices. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    /// Starts the BlueZ client. Why: the host starts each plugin.
    fn start(&self) {
        crate::start();
    }
    /// Answers GET /api/bluetooth. Why: the face polls this path.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/bluetooth").then(|| Ok(json_reply(&crate::status())))
    }
    /// Applies a POST /api/bluetooth. Why: the keys on the face send it.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/bluetooth").then(|| Ok(json_reply(&crate::control(&loads_object(body)?)?)))
    }
}

/// Plugs Bluetooth into the host. Why: the Tap host calls it when it starts.
pub fn plug() {
    wbs_plugin::register(&Bluetooth);
}
