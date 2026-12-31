# Monitor: the MONITORING bucket

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M475A Stereo Monitor Module: cue / headphones

```mermaid
flowchart LR
    M475A__input(["TAP BUS"])
    M475A__follow[["FOLLOW PHONES"]]
    M475A__fold(("STEREO FOLD"))
    M475A__level[/"LEVEL"\]
    M475A__dim[/"DIM"\]
    M475A__mute["MUTE"]
    M475A__soft["SOFT START"]
    M475A__mono["MONO"]
    M475A__limiter["CEILING LIMITER"]
    M475A__meter>"PEAK METER"]
    M475A__output(["HEADPHONES"])
    M475A__input --> M475A__fold
    M475A__fold --> M475A__level
    M475A__level --> M475A__dim
    M475A__dim --> M475A__mute
    M475A__mute --> M475A__mono
    M475A__mono --> M475A__limiter
    M475A__limiter --> M475A__output
    M475A__soft -.-> M475A__level
    M475A__follow -.-> M475A__output
    M475A__input --> M475A__meter
    M475A__limiter --> M475A__meter
```

### M475A OUT Stereo Monitor Module: one hardware output

```mermaid
flowchart LR
    M475A_OUT__input(["TAP BUS"])
    M475A_OUT__fold(("STEREO FOLD"))
    M475A_OUT__soft[/"SOFT START"\]
    M475A_OUT__mono["MONO"]
    M475A_OUT__limiter["CEILING LIMITER"]
    M475A_OUT__volume[/"SINK VOLUME"\]
    M475A_OUT__output(["HARDWARE OUTPUT"])
    M475A_OUT__input --> M475A_OUT__fold
    M475A_OUT__fold --> M475A_OUT__soft
    M475A_OUT__soft --> M475A_OUT__mono
    M475A_OUT__mono --> M475A_OUT__limiter
    M475A_OUT__limiter --> M475A_OUT__volume
    M475A_OUT__volume --> M475A_OUT__output
```

### M498 Bluetooth Module (control only, no audio processing)

```mermaid
flowchart LR
    M498__keys[["RADIO SCAN CONNECT"]]
    M498__controller["BLUETOOTHCTL"]
    M498__devices(["DEVICE LIST"])
    M498__keys -.-> M498__controller
    M498__controller --> M498__devices
```

### M431 McCurdy AMP-400 Monitor Amplifier (four channels, in the web page)

```mermaid
flowchart LR
    M431__input(["FLOW 1-4"])
    M431__buffer["JITTER BUFFER"]
    M431__level[/"LEVEL KNOB"\]
    M431__jack{{"PHONES JACK"}}
    M431__glow>"GRILLE GLOW"]
    M431__output(["THIS COMPUTER"])
    M431__input --> M431__buffer
    M431__buffer --> M431__level
    M431__level --> M431__jack
    M431__jack --> M431__output
    M431__level --> M431__glow
```

### M432 McCurdy AMP-100M Stereo Monitor (in the web page)

```mermaid
flowchart LR
    M432__input(["STEREO FLOW"])
    M432__power{{"POWER"}}
    M432__buffer["JITTER BUFFER"]
    M432__level[/"VOLUME"\]
    M432__bars>"LEVEL BARS"]
    M432__phase>"PHASE METER"]
    M432__output(["THIS COMPUTER"])
    M432__input --> M432__buffer
    M432__buffer --> M432__level
    M432__level --> M432__output
    M432__power -.-> M432__input
    M432__input --> M432__bars
    M432__input --> M432__phase
```

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **M475A Stereo Monitor Module** | THE SOUND OF YOUR HEADPHONES | [#monitoring](https://xtm.wbsps.ca/#monitoring) | [M475A](https://github.com/WardBeckSystems/MODULES.MONITORING.M475A-Stereo-Monitor-Module) | [wbs-headphones](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/tree/main/rust/headphones/src) |
| **M475A Stereo Monitor Module** | THE SOUND OF ONE HARDWARE OUTPUT | [#monitoring](https://xtm.wbsps.ca/#monitoring) | [M475A](https://github.com/WardBeckSystems/MODULES.MONITORING.M475A-Stereo-Monitor-Module) | [wbs-headphones](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/tree/main/rust/headphones/src) |
| **M498 Bluetooth Module** | FINDS AND CONNECTS BLUETOOTH DEVICES | [#monitoring](https://xtm.wbsps.ca/#monitoring) | new; from [M498](https://github.com/WardBeckSystems/MODULES.ROUTING.M498-Stereo-Selector) | [wbs-bluetooth](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/tree/main/rust/bluetooth/src) |
| **M431 McCurdy AMP-400 Monitor Amplifier** | FOUR FLOWS PLAYED ON THIS COMPUTER | [#monitoring](https://xtm.wbsps.ca/#monitoring) | new module | [web/mccurdy-amplifiers.ts](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/blob/main/web/mccurdy-amplifiers.ts) |
| **M432 McCurdy AMP-100M Stereo Monitor** | ONE STEREO FLOW, ITS LEVEL AND PHASE | [#monitoring](https://xtm.wbsps.ca/#monitoring) | new module | [web/mccurdy-amplifiers.ts](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/blob/main/web/mccurdy-amplifiers.ts) |
<!-- /made:top -->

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
| **M431** | A four-channel monitor amplifier, after the McCurdy AMP-400. Each channel plays one Tap flow in this browser. |
| **M432** | A stereo monitor amplifier with level and phase bars, after the McCurdy AMP-100M. |
| Settings → MONITOR OVERLOAD PROTECTION · Soft start | Each M475A fades up from −40 dB. |

The XTM also puts the two IFBs from [COMS.WBSps.ca](https://github.com/WardBeckSystems/M451-COMS.WBSps.ca) in this bucket,
after the M475As.

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the M475A Stereo Monitor Module" height="420">
<img src="docs/front-m475a-monitor-out.png" alt="The front of the M475A Stereo Monitor Module" height="420">
<img src="docs/front-m498-bluetooth.png" alt="The front of the M498 Bluetooth Module" height="420">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: MONITORING in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number M475A for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#monitoring](https://xtm.wbsps.ca/#monitoring). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**M475A Stereo Monitor Module**

1. WATCH HEADPHONES for the name of yours.
2. PICK an input on the red screens.
3. PUSH a CEILING key for the loudest level.
4. TURN the wheel to set the level.
5. LISTEN to the input in your headphones.

**M475A Stereo Monitor Module**

1. PICK an input on the red screens.
2. PUSH a CEILING key for the loudest level.
3. TURN the wheel to set the level.
4. LISTEN to the input on that output.

**M498 Bluetooth Module**

1. PUSH the key beside RADIO until it lights.
2. PUSH SCAN to look for devices.
3. PUSH the key beside your device.
4. WATCH the key turn green. It is connected.

**M431 McCurdy AMP-400 Monitor Amplifier**

1. PICK a flow at CHANNEL 1.
2. TURN the knob up. It plays here.
3. PUSH the jack for the headphones.
4. WATCH the grille glow with the level.

**M432 McCurdy AMP-100M Stereo Monitor**

1. PICK a flow at the McCurdy name.
2. PUSH POWER. The lamp lights.
3. TURN the knob for the volume.
4. WATCH LEFT, RIGHT and PHASE.
<!-- /made:use -->

There is one M475A for each physical sound output that the computer has switched on (one for each device output in its
sound settings; a multichannel device in one profile is one output), and it comes and goes with the device. Virtual,
loopback and network outputs have none. A new output is left as the computer has it: nothing gets louder or unmuted
until you act.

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
| PFL / AFL lamp | PFL IN MONITOR or AFL IN MONITOR while the monitor plays the console's listen bus in place of its source, and SOLO IN PLACE while that mode is on. A press on the Cue/HP one opens its circuit board. |
| Circuit board (Cue/HP) | The signal path of a strip with the four PFL (pre-fader listen) places, one choice for the console, and the SOLO mode: MONITOR ONLY or SOLO IN PLACE. |
| MUTE, DIM, MONO | MUTE silences the output (on the Speakers, both the router's path and the Tap's). DIM drops the level by 20 dB. MONO folds it to mono. |
| CEILING −6 / −12 / −18 / −24 dBFS | The level that the Tap's limiter never lets pass. |

MUTE, DIM, MONO, CEILING and the Tap's INPUT keys wait for the Tap: a dashed edge while the request is out, lit only
from the Tap's answer. No answer in 3 s, or a refusal: the key stays as it was, and the name screen shows the dot
alarm. While the Tap is away, the keys still take a press and say so.

M431 and M432 (the sound plays in this browser, after you touch a knob or POWER):

| Control | What it does |
|---|---|
| M431 CHANNEL n | Selects the flow of the channel. |
| M431 knob | Sets the level of the channel. Fully left is off. |
| M431 jack | Moves the channel to the headphone output that the M470W uses, or back. |
| M432 McCurdy wordmark | Selects the stereo flow. |
| M432 POWER lamp, knob | Turns the amplifier on or off. Sets the volume. |
| M432 bars | The LEFT and RIGHT level (0 = −18 dBFS) and the PHASE from 0° to 180°. |

Bluetooth:

| Control | What it does |
|---|---|
| Device strip and key | A blue dot-matrix strip for each named device (name, then kind · signal · battery). After five devices, a second module comes (BLUETOOTH 2). The key is lit while the device is connected. Push it to connect or disconnect. Click the strip to select the device. |
| SCAN | Scans for devices (stops after 60 s). |
| RADIO | Turns the Bluetooth radio on and off. |
| PAIR, TRUST, FORGET | Act on the selected device. |

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| M475A | in | `wbs_hw2` | – | – |

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `headphones/level` is `GetHeadphonesLevel` and `SetHeadphonesLevel`; by OSC, the address `/headphones/level`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/bluetooth`**

```json
{
  "available": false,
  "controller": { "address": "", "name": "", "powered": false, "discovering": false },
  "scanning": false,
  "scan_left": 0,
  "devices": [],
  "events": [],
  "dry_run": true,
  "reason": "bluetoothctl exited (bluetoothd not running?)"
}
```

**`POST /api/bluetooth`**

**`GET /api/headphones`**

```json
{
  "level": 0.5,
  "ceiling_db": -12,
  "follow": true,
  "source": "wbs_hw2",
  "mute": false,
  "mono": false,
  "dim": false,
  "soft_start": true,
  "dim_db": -20,
  "sources": [{ "bus": "wbs_hw2", "label": "Cue/HP" }, "… 4 more"],
  "safe_db": -40,
  "ramp_s": 3,
  "ceiling_range": [-24, 0],
  "headphones": [],
  "…": "3 more keys"
}
```

**`POST /api/headphones`**. The answer is the new state, as `GET` gives it.

```jsonc
{"level":0.5}
{"ceiling_db":-12}
```
<!-- /made:api -->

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

`POST /api/bluetooth` takes one of these bodies:

```jsonc
{"scan": true}
{"power": true}
{"address": "<device address>", "action": "connect"}   // connect, disconnect, pair, trust, untrust, forget
```

## Parameters

<!-- made:params -->
| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `headphones/level` | M475A CUE/HP · LEVEL | number | 0 … 1 | – | 0.01 | get, set |
| `headphones/ceiling` | M475A CUE/HP · CEILING | number | −24 … 0 | dB | 0.5 | get, set |
| `headphones/input` | M475A CUE/HP · INPUT | enum | wbs_hw2, wbs_hw1, wbs_input_bus, wbs_meter_tap, wbs_test_point | – | – | get, set |
| `headphones/follow` | M475A CUE/HP · FOLLOW | bool | true, false | – | – | get, set |
| `headphones/mute` | M475A CUE/HP · MUTE | bool | true, false | – | – | get, set |
| `headphones/mono` | M475A CUE/HP · MONO | bool | true, false | – | – | get, set |
| `headphones/dim` | M475A CUE/HP · DIM | bool | true, false | – | – | get, set |
| `headphones/soft_start` | MONITOR OVERLOAD PROTECTION | bool | true, false | – | – | get, set |

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-bluetooth`](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/tree/main/rust/bluetooth/src)

| Public item | What it does |
|---|---|
| `fn plug()` (`plugin`) | Plugs Bluetooth into the host. |
| `fn start()` | Starts the module: the bluetoothctl client thread and the scan timer thread (Linux, with bluez only). |
| `fn status() -> Value` | Gives the GET /api/bluetooth reply: the controller, the scan, the sorted devices and the events. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives the devices of the module (GET /api/plugins): the controller, then each paired or connected device (not each device that a scan heard). |
| `fn control(body: &Map<String, Value>) -> Result<Value, String>` | Applies a POST /api/bluetooth: scan, power, or a device action. |

Crate [`wbs-headphones`](https://github.com/WardBeckSystems/M475A-Monitor.WBSps.ca/tree/main/rust/headphones/src)

<details>
<summary>29 public items</summary>

| Public item | What it does |
|---|---|
| `fn ramp_decibels(elapsed_seconds: f64, knob: f64) -> f64` | Gives the gain of a feed `elapsed_seconds` after it started, in decibels: SAFE_DECIBELS fades up to the knob in RAMP_SECONDS. |
| `struct Limiter` | A peak limiter: instant attack, about 150 milliseconds of release, then a hard clamp at the ceiling. |
| `fn new() -> Self` (`Limiter`) | Makes a limiter at unity gain. |
| `fn frame(&mut self, left: &mut f32, right: &mut f32, ceiling: f32)` (`Limiter`) | Limits one stereo frame in place to `ceiling` (linear). |
| `fn plug()` | Plugs the M475As into the host: the plugin, the parameters and the headphones service. |
| `struct Phones` | A connected pair of headphones. |
| `fn find(sinks: &[Value]) -> Vec<Phones>` | Gives the headphones among `pactl -f json list sinks`: Bluetooth outputs, and ALSA (Advanced Linux Sound Architecture) outputs on a headphones port. |
| `fn sink_volume_argument(settings: &Settings) -> String` | Gives the raw pactl volume of a hardware output from its M475A: the wheel (knob_decibels, the bottom off) and DIM. |
| `struct HardwareOutput` | A hardware output on the host: a sound card sink that is not headphones and not a Tap bus. |
| `fn outputs_of(sinks: &[Value], phones: &[Phones]) -> Vec<HardwareOutput>` | Gives the hardware outputs among `pactl -f json list sinks` that get their own M475A: each sink except the Tap's buses (`wbs_*`), the XTM's (Ward-Beck XTM … |
| `fn parse_saved(saved: Option<&Value>) -> (Settings, BTreeMap<String, OutputSettings>)` | Reads the saved file: the Cue/HP settings (top-level keys, as before) and the settings of each output (under "outputs"). |
| `const SAFE_DECIBELS: f64 = -40.0` | The level where a feed starts, in decibels, before it fades up to the knob. |
| `const RAMP_SECONDS: f64 = 3.0` | The time of the fade-in, in seconds. |
| `const QUIET: f32 = 1e-4` | The level of silence: each sample under −80 dBFS. |
| `const QUIET_SECONDS: f64 = 1.0` | The time of silence after which the feed starts soft again, in seconds. |
| `const CEILING_MINIMUM: f64 = -24.0` | The lowest ceiling, in dBFS. |
| `const CEILING_MAXIMUM: f64 = 0.0` | The highest ceiling, in dBFS. |
| `const SOURCES: [(&str, &str); 5]` | The input selector of the M475A: what it hears (a Tap bus, through its monitor), with its label. |
| `const DIM_DECIBELS: f64 = -20.0` | The drop of DIM, in decibels. |
| `struct Settings` | The settings of one M475A. |
| `fn knob_decibels(level: f64) -> Option<f64>` | Gives the gain of the knob in decibels: 60 decibels of travel, 0 at full. |
| `struct OutputSettings` | The settings of one hardware output's M475A: the same controls as Cue/HP. |
| `fn apply(settings: &mut Settings, data: &serde_json::Map<String, Value>, may_be_off: bool) -> Result<(), String>` | Applies a POST body to the settings of one M475A. |
| `fn plan(running: &[(String, String)], wanted: &[(String, String)]) -> (Vec<String>, Vec<String>)` | Gives the feeds to stop and the feeds to start. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives the devices of the module (GET /api/plugins): the Cue/HP M475A (it feeds each pair of headphones), then the M475A of each hardware output. |
| `fn status() -> Value` | Gives the GET /api/headphones reply: the Cue/HP settings, the headphones, the outputs and the levels. |
| `fn set(data: &serde_json::Map<String, Value>) -> Result<Value, String>` | Applies a POST /api/headphones. |
| `fn feeds_from(bus: &str) -> bool` | Tells if an output's M475A listens to `bus`. |
| `fn start()` | Starts the watcher: it looks for headphones and hardware outputs, and starts and stops the feeds to match, when the sound server says that a sink, a card or … |

</details>

### Face

| Export | File | What it is |
|---|---|---|
| `class BluetoothView` | [web/bluetooth-view.ts](web/bluetooth-view.ts) | The Bluetooth modules in a bay. |
| `const outputName` | [web/headphones-module.ts](web/headphones-module.ts) | Gives the short name of an output: "GP104 High Definition Audio Controller Digital Stereo (HDMI 2)" → "HDMI 2". |
| `hpStatus(daemonUrl)` | [web/headphones-module.ts](web/headphones-module.ts) | Gives the GET /api/headphones reply (null: no Tap). |
| `class HeadphonesModule` | [web/headphones-module.ts](web/headphones-module.ts) | One M475A module: Cue/HP (no `sink`) or the M475A of one hardware output. |
| `class M475aBank` | [web/m475a-bank.ts](web/m475a-bank.ts) | The bank of M475As. |
| `mountMcCurdyAmplifiers(bay)` | [web/mccurdy-amplifiers.ts](web/mccurdy-amplifiers.ts) | Puts the M431 (AMP-400) and the M432 (AMP-100M) at the end of the MONITORING bay and starts them. |
| `class MonitorView` | [web/monitor-view.ts](web/monitor-view.ts) | The MONITORING bucket view. |
| `bindSoftStart(box)` | [web/soft-start.ts](web/soft-start.ts) | Connects the Soft start check box to the Tap's `soft_start`: each M475A fades up from −40 decibels. |
| `const TURNS` | [web/wheel.ts](web/wheel.ts) | The number of turns from silence to full. |
| `const accel` | [web/wheel.ts](web/wheel.ts) | Gives the acceleration for a speed (turns a second, smoothed). |
| `const LEDS` | [web/wheel.ts](web/wheel.ts) | The number of lamps in the LED ring: 25 lamps over 270° (7 o'clock to 5 o'clock), lit up to the level. |
| `const wheelArt` | [web/wheel.ts](web/wheel.ts) | Gives the drawing of the wheel. |

`data-*` handles (the code looks for them): `data-bt`, `data-hp-ceil`, `data-hp-ch`, `data-hp-key`, `data-hp-sink`, `data-hp-src`, `data-key`, `data-mark`, `data-mc-bar`, `data-mc-flow`, `data-mc-flow-name`, `data-mc-glow`, `data-mc-jack`, `data-mc-model`, `data-mc-phase`, `data-mc-power`, `data-row`, `data-sig`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-homage`, `data-mc-channel`, `data-rack-units`, `data-title`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-headphones` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/Monitor.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-headphones = { path = "../../Monitor.WBSps.ca/rust/headphones" }
```

The example [rust/headphones/examples/use_it.rs](rust/headphones/examples/use_it.rs):

```rust
//! Protects the ears as an M475A does: the soft start, then the limiter at the CEILING.
use wbs_headphones::{knob_decibels, ramp_decibels, Limiter};

fn main() {
    let knob = knob_decibels(1.0).expect("not off"); // the level wheel at full: 0 decibels
    let ceiling = 10f32.powf(-12.0 / 20.0); // CEILING -12 dBFS (decibels relative to full scale)
    let mut limiter = Limiter::new();
    for second in 0..=3 {
        let gain = 10f64.powf(ramp_decibels(second as f64, knob) / 20.0) as f32;
        let (mut left, mut right) = (gain, -gain); // a full-scale sample
        limiter.frame(&mut left, &mut right, ceiling);
        assert!(left.abs() <= ceiling && right.abs() <= ceiling);
        println!("{second} s: {left:.3} {right:.3}");
    }
}
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-bluetooth -p wbs-headphones
cargo run -p wbs-headphones --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-bluetooth` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a Tap plugin**: `wbs-headphones` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `Monitor.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/app.ts`):

  ```ts
  mountLazy(monitorStageElement, () => import('../Monitor.WBSps.ca/web'), (loaded, element) => new loaded.MonitorView(element, { links: webRouter?.monitorLinks() }).build());
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

Two crates, each for one job. `wbs-headphones` has the soft start (`ramp_db`) and the limiter (`Limiter`) as plain
functions: use them where a person wears headphones. `wbs-bluetooth` works only with the Audio Tap. In the XTM, the face
goes on a page with:

```ts
import { MonitorView } from './Monitor.WBSps.ca/web';
new MonitorView(el, { links: webRouter.monitorLinks() }).build();   // + @import "Monitor.WBSps.ca/web/monitor.css"
```

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs Monitor.WBSps.ca
```
<!-- /made:test -->

## MIDI 2.0

The draft profile is in [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json). `tools/midi2_profiles.py` writes these files. Do not edit them. `7D` is the
development manufacturer identifier.

| Plugin | Profile identifier | Bucket | Parameters |
|---|---|---|---|
| `headphones` | `7D 00 00 09 01` | MONITORING, 9 | The eight `headphones/…` parameters of Cue/HP |
| `bluetooth` | `7D 00 00 13 01` | CONTROL, 19 | None |

## Install and deploy

- **Tap:** download a release of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap). As an alternative, build it in its folder with `cargo build --release`.
- **Tap on Linux:** `linux/install.sh` installs the build as a user service. The Tap README gives the Windows and macOS steps.
- **Test the crates:** in the Tap folder, run `cargo test -p wbs-headphones -p wbs-bluetooth`.
- **Face:** this repository is a submodule of [XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca). Commit here first. Then update the submodule pointer in the XTM.
- **Check:** in the XTM folder, run `node tools/module-test.mjs Monitor.WBSps.ca`.
- **Publish (maintainer only):** in the XTM folder, run `tools/deploy-window.sh "<short description>"`. This command builds the site, uploads it, commits and pushes.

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
| `web/mccurdy-amplifiers.ts`, `web/mccurdy-amplifiers.css` | The M431 and M432 amplifiers |
| `web/monitor.css` | The face's styles |
| `module.json` | The cards of the modules: their names, their guides and where their code is |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |

The face imports shared parts only through the XTM shell. The router's `RouterLink` type comes from
`src/modules/router-flows.ts`, not from [WebRouter](https://github.com/WardBeckSystems/M498-Web-Router.WBSps.ca). The INPUT ring is
the XTM's `src/views/xtm/lib/dot-step.ts`. The theme rules are in the XTM's `css/themes/`. The XTM shell re-exports
`wheelArt` for other faces (`src/modules/wheel-art.ts`). Both crates are mounted in the Tap as `modules/Monitor.WBSps.ca/`
and depend only on the shell libraries.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/bluetooth/Cargo.toml
cargo test --locked --manifest-path rust/headphones/Cargo.toml
```

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer.
