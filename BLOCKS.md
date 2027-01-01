# Block diagrams: SUB MODULE - Monitor.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M475A Stereo Monitor Module: cue / headphones

Read from: [rust/headphones/src/watch.rs](rust/headphones/src/watch.rs), [rust/headphones/src/dsp.rs](rust/headphones/src/dsp.rs), [rust/headphones/src/lib.rs](rust/headphones/src/lib.rs), [rust/headphones/src/preselect.rs](rust/headphones/src/preselect.rs), [rust/headphones/src/checks.rs](rust/headphones/src/checks.rs)

```mermaid
flowchart LR
    M475A__input(["TAP BUS"])
    M475A__follow[["FOLLOW PHONES"]]
    M475A__fold(("STEREO FOLD"))
    M475A__hear(["HEAR 1 TO 4"])
    M475A__level[/"LEVEL"\]
    M475A__dim[/"DIM"\]
    M475A__mute["MUTE"]
    M475A__soft["SOFT START"]
    M475A__mono["MONO · CUT · Ø R"]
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
    M475A__hear --> M475A__level
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| TAP BUS | input | One of the Tap's five buses, recorded with 20 ms latency, 48 kHz float | `headphones/input` |
| FOLLOW PHONES | control | Feeds each headphone or Bluetooth output that appears | `headphones/follow` |
| STEREO FOLD | mixer | A 5.1 bus is folded to stereo (low frequency channel left out) | – |
| HEAR 1 TO 4 | input | One of four flows of the Tap in place of the input, with a cross-fade of 10 ms. A flow that stopped: silence | – |
| LEVEL | gain | Wheel 0 to 1 = -60 to 0 dB, off at the bottom | `headphones/level` |
| DIM | gain | Down by the DIM DEPTH (-30 to -10 dB, -20 at the start), reached in 10 ms | `headphones/dim` `headphones/dim_depth` |
| MUTE | mute | Silence | `headphones/mute` |
| SOFT START | dynamics | Fades from -40 dB to the knob over 3 s at the start and after 1 s of quiet (below -80 dBFS) | `headphones/soft_start` |
| MONO · CUT · Ø R | processor | The checks in one matrix: the polarity of right, then MONO (half of left + right), then CUT L and CUT R. A change glides in 10 ms | `headphones/mono` |
| CEILING LIMITER | dynamics | Stereo-linked peak limiter: instant attack, 150 ms release, then hard clamp at -24 to 0 dBFS | `headphones/ceiling` |
| PEAK METER | meter | Source peak per channel and output peak, each second | – |
| HEADPHONES | output | Played with 40 ms latency | – |

## M475A OUT Stereo Monitor Module: one hardware output

Read from: [rust/headphones/src/watch.rs](rust/headphones/src/watch.rs), [rust/headphones/src/dsp.rs](rust/headphones/src/dsp.rs), [rust/headphones/src/sinks.rs](rust/headphones/src/sinks.rs), [rust/headphones/src/preselect.rs](rust/headphones/src/preselect.rs), [rust/headphones/src/checks.rs](rust/headphones/src/checks.rs), [rust/headphones/src/control_room.rs](rust/headphones/src/control_room.rs)

```mermaid
flowchart LR
    M475A_OUT__input(["TAP BUS"])
    M475A_OUT__fold(("STEREO FOLD"))
    M475A_OUT__hear(["HEAR 1 TO 4"])
    M475A_OUT__soft[/"SOFT START"\]
    M475A_OUT__mono["MONO · CUT · Ø R"]
    M475A_OUT__limiter["CEILING LIMITER"]
    M475A_OUT__volume[/"SINK VOLUME"\]
    M475A_OUT__output(["HARDWARE OUTPUT"])
    M475A_OUT__input --> M475A_OUT__fold
    M475A_OUT__fold --> M475A_OUT__soft
    M475A_OUT__soft --> M475A_OUT__mono
    M475A_OUT__mono --> M475A_OUT__limiter
    M475A_OUT__limiter --> M475A_OUT__volume
    M475A_OUT__volume --> M475A_OUT__output
    M475A_OUT__hear --> M475A_OUT__soft
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| TAP BUS | input | The bus picked for this output, 20 ms latency | – |
| STEREO FOLD | mixer | A 5.1 bus is folded to stereo | – |
| HEAR 1 TO 4 | input | One of four flows of the Tap in place of the input, with a cross-fade of 10 ms. A flow that stopped: silence | – |
| SOFT START | gain | Unity, fading up from -40 dB over 3 s at the start and after 1 s of quiet (the soft start setting of the cue module) | – |
| MONO · CUT · Ø R | processor | The checks in one matrix: the polarity of right, then MONO (half of left + right), then CUT L and CUT R. A change glides in 10 ms | – |
| CEILING LIMITER | dynamics | Instant attack, 150 ms release, hard clamp at the ceiling, -24 to 0 dBFS | – |
| SINK VOLUME | gain | Level, DIM (by the output's own DIM DEPTH, in steps of 2 dB) and MUTE are set on the sound server's output, after the limiter; for the Speakers the level is the router's monitor gain. A pair of the control room adds its trim, and is muted while the other pair plays | – |
| HARDWARE OUTPUT | output | Played with 40 ms latency | – |

## M498 Bluetooth Module (control only, no audio processing)

Read from: [rust/bluetooth/src/lib.rs](rust/bluetooth/src/lib.rs)

```mermaid
flowchart LR
    M498__keys[["RADIO SCAN CONNECT"]]
    M498__controller["BLUETOOTHCTL"]
    M498__devices(["DEVICE LIST"])
    M498__keys -.-> M498__controller
    M498__controller --> M498__devices
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| RADIO SCAN CONNECT | control | Keys of the module | – |
| BLUETOOTHCTL | processor | Runs the commands of the system's Bluetooth controller (pair, connect) | – |
| DEVICE LIST | output | Controller first, then paired devices | – |

## M431 McCurdy AMP-400 Monitor Amplifier (four channels, in the web page)

Read from: [web/mccurdy-amplifiers.ts](web/mccurdy-amplifiers.ts)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| FLOW 1-4 | input | Each channel receives a flow from the Tap over a WebSocket | – |
| JITTER BUFFER | delay | AudioWorklet: starts at 80 ms, above 300 ms it drops back to 80 ms | – |
| LEVEL KNOB | gain | -60 to +6 dB, fully left shuts the channel; 15 ms smoothing | – |
| PHONES JACK | switch | Plays on the headphone output or on the default output | – |
| GRILLE GLOW | meter | Peak with a 20 dB per second fall, after the level, shown over 60 dB | – |
| THIS COMPUTER | output | Sound of the web browser | – |

## M432 McCurdy AMP-100M Stereo Monitor (in the web page)

Read from: [web/mccurdy-amplifiers.ts](web/mccurdy-amplifiers.ts)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| STEREO FLOW | input | The master flow unless another is picked, over a WebSocket | – |
| POWER | switch | Opens or closes the stream | – |
| JITTER BUFFER | delay | AudioWorklet: starts at 80 ms, above 300 ms it drops back to 80 ms | – |
| VOLUME | gain | -60 (off) to +6 dB, starts at -12; 15 ms smoothing | – |
| LEVEL BARS | meter | Mean square with a 100 ms time constant, read as a sine peak; 0 = -18 dBFS; before the volume | – |
| PHASE METER | meter | Correlation of left and right over 300 ms, shown as 0 to 180 degrees on ten lamps | – |
| THIS COMPUTER | output | Sound of the web browser | – |
