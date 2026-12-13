/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The public entry of the Monitor face: the MONITORING rack and its modules. Import web/monitor.css one time beside it.
 *
 * Why: the user asked for a rack of what the user listens on (user, 2026-12-03: after Loudness, before Routing).
 * src/app.ts uses MonitorView and bindSoftStart. The XTM shell (src/modules/wheel-art.ts) uses wheelArt.
 */
export { MonitorView, type MonitorOptions } from './monitor-view';
export { M475aBank } from './m475a-bank';
export { HeadphonesModule, wheelArt, hpStatus, outputName, bindSoftStart, type HwOutState, type RouterLink } from './headphones-module';
export { BluetoothView } from './bluetooth-view';
