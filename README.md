# Monitor: the MONITORING bucket

Monitor.WBSps.ca holds the MONITORING bucket of the Ward-Beck XTM: what the user listens on.

- The XTM shows it as the **monitoring** view in the OUTPUTS drop-up of the footer.
- The Ward-Beck Audio Tap does the work: `/api/headphones` (crate `wbs-headphones`) and `/api/bluetooth` (crate
  `wbs-bluetooth`).
- The polls run only while the bucket is on screen. Rest the pointer on a control to see its API call.

| Module | What it does |
|---|---|
| **M475A** Cue/HP | The stereo monitor of the headphones. The Tap feeds each connected pair of headphones (Bluetooth or the wired jack) from the Cue/HP bus. |
| **M475A** for each hardware output | One for each hardware output of the Tap (the speakers, the loopback card, each sound card plugged in later). A module comes and goes with its output. |
| **M498** Bluetooth | The Bluetooth devices around the Tap and the keys of the radio. |
| Settings → MONITOR OVERLOAD PROTECTION · Soft start | Each M475A fades up from −40 dB. |

The XTM also puts the two IFBs from [COMS.WBSps.ca](https://github.com/WardBeckSystems/COMS.WBSps.ca) in this bucket,
after the M475As.

## How to use

Connect your headphones first, by cable or with the Bluetooth module. The M475A with the foot CUE / HEADPHONES finds
them by itself. Set a CEILING before you turn the wheel up: no peak goes louder than that.

Each new sound starts quiet and fades up in 3 seconds. This protects your ears. Settings → Soft start turns it off.

## Controls

M475A:

| Control | What it does |
|---|---|
| Name | Yellow dot-matrix screen: the name of the output (8 characters). It shows **NO TAP** while the Tap is away, and a dot alarm when the Tap did not take a key (for example NOT MUTED; the tooltip has the whole message, "NOT MUTED: TAP did not answer"). |
| INPUT | A list of red two-line dot-matrix screens, one for each input. The input that plays is green. An output's OFF is its own row, last and never lit. A lit row pressed again stays. The Speakers and Cue/HP step through the router's inputs (`RouterLink`). The other outputs step through the Tap's buses (Cue/HP, Speakers, To Tap, Meter, Test point). |
| Bars | One bar for each channel of the source (six for 5.1, folded to stereo at the output). |
| HEADPHONES | The headphones that the Tap found (Cue/HP only). Lit while the Tap feeds them. |
| Level wheel | Ten turns from silence to full, with an LED ring. Spin faster for bigger steps, or scroll. Double-click: half. On the Speakers, the wheel is the router's speaker level. |
| MUTE, DIM, MONO | MUTE silences the output (on the Speakers, both the router's path and the Tap's). DIM drops the level by 20 dB. MONO folds it to mono. |
| CEILING −6 / −12 / −18 / −24 dBFS | The level that the Tap's limiter never lets pass. |

MUTE, DIM, MONO, CEILING and the Tap's INPUT keys wait for the Tap: a dashed edge while the request is out, lit only
from the Tap's answer. No answer in 3 s, or a refusal: the key stays as it was, and the name screen shows the dot
alarm. While the Tap is away, the keys still take a press and say so.

Bluetooth:

| Control | What it does |
|---|---|
| Device strip and key | A blue dot-matrix strip for each named device (name, then kind · signal · battery). After five devices, a second module comes (BLUETOOTH 2). The key is lit while the device is connected. Push it to connect or disconnect. Click the strip to select the device. |
| SCAN | Scans for devices (stops after 60 s). |
| RADIO | Turns the Bluetooth radio on and off. |
| PAIR, TRUST, FORGET | Act on the selected device. |

## API

```
GET  /api/headphones  {level, ceiling_db, follow, source, mute, mono, dim, soft_start, sources, headphones, peak_db,
                       outputs: [{sink, label, card, card_name, level, ceiling_db, source, mute, mono, dim, hears,
                                  feeding, ramping, peak_db, source_db}]}
POST /api/headphones  {"level": 0-1, "ceiling_db": -24…0, "follow", "source": bus, "mute", "mono", "dim", "soft_start"}   (Cue/HP)
POST /api/headphones  {"sink": "<output>", "level", "ceiling_db", "source": bus | "" (off), "mute", "mono", "dim"}

GET  /api/bluetooth   {available, reason?, controller, scanning, scan_left, devices: [...], events: [...], dry_run}
POST /api/bluetooth   {"scan": bool} | {"power": bool} | {"address", "action": "connect"|"disconnect"|"pair"|"trust"|"untrust"|"forget"}
```

- The Tap keeps the M475A settings in `headphones.json` beside its log, for each sink. An output that comes back finds
  its M475A as before.
- An output's M475A that selects a bus already linked to it by a plain HW OUT link takes that link over (no double
  feed), and gives it back when it lets go.
- The parameters `headphones/…` give the Cue/HP M475A to IS-07, IS-12, the API card and LOGIC.
- Bluetooth uses BlueZ (`bluetoothctl`, Linux only). Under `WBS_DRY_RUN`, only the scan runs.

## Reuse it

Two crates, each for one job. `wbs-headphones` has the soft start (`ramp_db`) and the limiter (`Limiter`) as plain
functions: use them where a person wears headphones. `wbs-bluetooth` works only with the Audio Tap. In the XTM, the face
goes on a page with:

```ts
import { MonitorView } from './Monitor.WBSps.ca/web';
new MonitorView(el, { links: webRouter.monitorLinks() }).build();   // + @import "Monitor.WBSps.ca/web/monitor.css"
```

## Files

| File | Job |
|---|---|
| `rust/headphones/src/lib.rs` | The M475A settings, the state, `GET`/`POST /api/headphones`, the devices list and the start |
| `rust/headphones/src/sinks.rs` | The headphones and the hardware outputs among the host's sinks, their volume, the plain HW OUT links |
| `rust/headphones/src/dsp.rs` | The fade-in (soft start) and the peak limiter |
| `rust/headphones/src/watch.rs` | The watcher (each 0.5 s) and the feed threads (parec → gain → limiter → pacat) |
| `rust/headphones/src/store.rs` | The settings in `headphones.json` |
| `rust/headphones/src/plugin.rs` | The plugin for the Tap host: the route, the devices, the parameters and the headphones service |
| `rust/headphones/examples/use_it.rs` | The shortest use of the crate |
| `rust/headphones/build.rs` | Writes the plugin's endpoint catalogue |
| `rust/bluetooth/src/lib.rs` | The Bluetooth state, `GET`/`POST /api/bluetooth`, the devices list and the start |
| `rust/bluetooth/src/client.rs` | The `bluetoothctl` child, its commands and the scan timer |
| `rust/bluetooth/src/parse.rs` | The parser of the `bluetoothctl` output |
| `rust/bluetooth/src/plugin.rs` | The plugin for the Tap host |
| `rust/bluetooth/build.rs` | Writes the plugin's endpoint catalogue |
| `web/index.ts` | The public entry of the face |
| `web/monitor-view.ts` | The MONITORING rack: the M475A bank and the Bluetooth modules |
| `web/m475a-bank.ts` | One M475A for Cue/HP and one for each hardware output |
| `web/headphones-module.ts` | One M475A module: its markup, keys, wheel events and paint |
| `web/wheel.ts` | The drawing and the feel of the level wheel |
| `web/soft-start.ts` | The Soft start check box in Settings |
| `web/bluetooth-view.ts` | The Bluetooth modules |
| `web/monitor.css` | The face's styles |
| `module.json` | The cards of the modules: their names, their guides and where their code is |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |

The face imports shared parts only through the XTM shell. The router's `RouterLink` type comes from
`src/modules/router-flows.ts`, not from [WebRouter](https://github.com/WardBeckSystems/WebRouter). The INPUT ring is
the XTM's `src/views/xtm/lib/dot-step.ts`. The theme rules are in the XTM's `css/themes/`. The XTM shell re-exports
`wheelArt` for other faces (`src/modules/wheel-art.ts`). Both crates are mounted in the Tap as `modules/Monitor.WBSps.ca/`
and depend only on the shell libraries.

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer.
