# Test: MONITORING

## Automated test

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca)):

```sh
node tools/module-test.mjs Monitor.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| Links | Each link in the Markdown and HTML of this repo resolves. The files are tracked by git. The `#anchors` are on their headings. |
| `cargo test -p wbs-headphones` | The devices list (Cue/HP, then each output). The output volume follows the wheel. Only Bluetooth headphones and plugged jacks are headphones. The fade-in. The limiter never passes the ceiling. Each other output gets its own M475A. An output's M475A starts off. Bad values change nothing. The saved file keeps the old keys. The feed plan. Each parameter reads a value. The DIM DEPTH: a value outside −30 … −10 changes nothing, two outputs keep two depths, an old file gives 20 dB. The gain glide: DIM never moves the gain by more than one glide step for each frame, a soft start jumps. The output volume: steps of at most 2 dB that end on the target, a new wish replaces the old, MUTE comes before the volume. |
| `cargo test -p wbs-bluetooth` | The devices list (the controller, then the paired devices). The prompts and colours are removed. Numbers and addresses are read. |
| The XTM, headless, on MONITORING → MONITORING | The M475A of Cue/HP (one more for each hardware output only when a Tap answers), the M431 with 3 or more knobs and 2 or more jacks, the M432, `.dv-m498`, no part outside a module, no script error. With the Tap shut out in the page (nothing sent), the MUTE of Cue/HP stays unlit and its name screen shows the dot alarm "NOT MUTED: TAP did not answer". |
| `GET /api/headphones`, `GET /api/bluetooth` (only when the Tap answers on :8467) | The listed keys |

Exit 0: each part passed or was skipped. A failure gives the reason under the summary table. The screenshot is in
the scratch folder. Add `--external` to check the outside links too.

## Test by hand

Start the Audio Tap (`http://localhost:8467`) and open the XTM.

1. Open MONITORING → MONITORING. Make sure that there is an M475A for Cue/HP and one for each hardware output of the Tap.
2. On an M475A, pick an INPUT row. Make sure that it is green while something plays, and the bars follow the source.
   Push the OFF row (last) of an output: the output goes off.
3. Turn the level wheel. Make sure that the LED ring and the level follow. Make sure that MUTE silences it, MONO folds
   it and CEILING −6 … −24 limits the peaks. Each key lights only after the Tap answers.
4. Stop the Tap and push MUTE. Make sure that it stays unlit and the yellow name screen blinks NOT MUTED (tooltip:
   "NOT MUTED: TAP did not answer").
4a. DIM DEPTH, with a 1 kHz tone: push DIM on and off on wired and on Bluetooth headphones, on a USB card and on
   HDMI. Record at the socket and look for a jump: there must be none. Set 10 dB on one output and 30 dB on another,
   restart the Tap, and make sure that both are kept. Push DIM and MUTE quickly, in both orders. This step is not
   tested by a program: it needs real outputs.
4b. Control room, with two real pairs of loudspeakers: on the CONTROL ROOM module pick the output of pair A and of
   pair B. Play a 1 kHz tone and push A and B many times: there must be no click, and never both pairs at a time.
   Set the trim of the louder pair until both are equally loud (a level meter at the listening place). Push CUT L,
   CUT R and Ø R (with MONO: a centre voice almost goes away), then NORMAL: its lamp goes dark. Set a flow on HEAR 2,
   push the key, stop the source: the window shows GONE and the key stays lit. Unplug the pair that plays: the
   other pair plays. This step is not tested by a program: it needs real loudspeakers.
5. Plug in a sound card: make sure that its M475A comes. Unplug it: make sure that it goes.
6. Set Settings → MONITOR OVERLOAD PROTECTION → Soft start on. Make sure that each M475A fades up from −40 dB.
7. Bluetooth: push SCAN and make sure that the devices show on the blue strips. Push the key of a device to connect
   it (lit) or disconnect it. Make sure that PAIR, TRUST and FORGET act on the selected device.
8. On an M431 channel, turn the knob up. Make sure that the flow plays. On the M432, push POWER. Make sure that the
   bars move. This step is not tested.

Last test by hand: no record in this repository.

## Links

[.github/workflows/links.yml](.github/workflows/links.yml) checks each Markdown link on each push, each pull request
and each week (two at a time; a 429 counts as a pass).

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/bluetooth/Cargo.toml
cargo test --locked --manifest-path rust/headphones/Cargo.toml
```
