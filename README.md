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

### M475A OUT Stereo Monitor Module: one hardware output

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

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

- M475A Stereo Monitor Module
- M475A Stereo Monitor Module
- Control Room
- M498 Bluetooth Module
- M431 McCurdy AMP-400 Monitor Amplifier
- M432 McCurdy AMP-100M Stereo Monitor

### M475A Stereo Monitor Module

#### What it is for

This M475A is for the headphones of this computer. Use it to select what you hear and to protect your ears with a ceiling.

#### How it works

The Audio Tap finds the headphones, wired or Bluetooth, and sends them the input that is green. When you connect headphones, the sound starts at −40 dB and rises to your level in 3 s. When you take them away, the feed stops and does not go to the loudspeakers. A limiter holds each peak under the CEILING.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Name screen** | Shows Cue/HP. It shows NO TAP without an Audio Tap, and an alarm such as NOT MUTED when the Tap did not take a key. |
| 2 | **Channel bars** | Show the level of each channel of the input, from −60 to 0 dBFS. An input of six channels has six bars and is folded to stereo. |
| 3 | **INPUT list** | Selects what the headphones hear. The input that plays is green, the others are red. |
| 4 | **SOLO INPUTS: PFL and AFL** | Show the two solo inputs of the module. A lamp is amber while a key of the console holds that bus active. A lamp is green while the module plays that bus in place of its input. |
| 5 | **SOLO IN** | While it is lit, the module plays PFL or AFL when a listen key of the console is in. A push turns SOLO ASSIGN to OFF or to DIRECT. SOLO ASSIGN has one more place, LOGIC, on the circuit board of the module. |
| 6 | **SOLO CLEAR** | Lights while a SOLO, PFL or AFL key is in. One push puts them all out. SOLO SAFE and the solo mode stay. The tooltip names the channels that are on. |
| 7 | **SOLO ASSIGN** | On the circuit board of this module. Sets if the module obeys the solo inputs: OFF, DIRECT or LOGIC. The board also shows which solo input is active and which bus the module plays. |
| 8 | **PFL point and SOLO mode** | On the circuit board of this module. Set where PFL takes each channel, and if SOLO only feeds the monitor or cuts the masters. One choice for the whole console. While a show is ON AIR, SOLO IN PLACE takes two presses: the first press makes the key say PRESS AGAIN, and the second press within 3 seconds turns it on. MONITOR ONLY always takes one press. |
| 9 | **HEADPHONES** | Lists the headphones that the Tap found. The pair that gets sound is lit. |
| 10 | **MUTE** | Silences the module. |
| 11 | **DIM** | Lowers the level by the DIM DEPTH, without a click. Push it again to go back. |
| 12 | **DIM DEPTH** | Sets how far DIM goes: 10, 15, 20 or 30 dB. The start is 20. BACK and NEXT go round the ring, and a push on the screen opens the list. The screen is green while DIM is in. Each M475A keeps its own depth, also after a restart. The group does not show with an older Audio Tap. |
| 13 | **MONO** | Puts left and right together on both sides. |
| 14 | **Level wheel** | Sets the level of the headphones. It has ten turns from silence to full, and starts at half. Turn it faster for larger steps. A double-click sets half. The ring of lamps shows the level. |
| 15 | **CEILING -6, -12, -18, -24** | Set the highest peak, in dBFS, that the headphones can get. The start is −12. A second push on -6 changes it to 0, and the key then shows 0. |

#### How to listen with headphones

1. Push CEILING -12.
2. Connect the headphones.
3. Wait until their name lights at HEADPHONES.
4. Pick an input in the list.
5. Turn the wheel to a comfortable level.

**Result:** You hear the input, and no peak goes over −12 dBFS.

#### How to answer a person in the room

1. Push DIM.
2. Talk to the person.
3. Push DIM again.

**Result:** The sound was down by the DIM DEPTH (20 dB at the start) and is now at your level again.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| HEADPHONES shows none connected. | The computer does not see the headphones. | Connect the plug again, or connect the pair on the M498 Bluetooth module. |
| The bars move, but the headphones are silent. | MUTE is in, or the wheel is at zero. | Push MUTE, and turn the wheel up. |
| Loud parts sound flat. | The limiter works at the CEILING. | Turn the wheel down, or select a higher ceiling. |
| The name screen shows an alarm after a push. | The Audio Tap did not answer in 3 s. The key stays as it was. | Make sure that the Tap runs, then push the key again. |

#### Good to know

- In SETTINGS, MONITOR OVERLOAD PROTECTION turns the slow start off and on for all M475A modules.
- SOLO ASSIGN says if the module obeys the solo inputs. OFF: never. DIRECT: the module plays PFL, else AFL, by itself. LOGIC: an ARMED program of LOGIC says what the module plays. At the start the Cue/HP module is DIRECT and each other output is OFF.
- With SOLO ASSIGN on LOGIC and no ARMED program, the module acts as DIRECT. The face then reads DIRECT: NO PROGRAM.
- An output with no INPUT cannot play a solo. The face then reads NO INPUT: SOLO NOT HEARD.
- A program can ask for MUTE or DIM while a solo is active. Your own MUTE and DIM keys do not change.

### M475A Stereo Monitor Module

#### What it is for

This M475A is the volume control of one hardware output, such as the loudspeakers or an HDMI output. The bucket has one for each output that the Audio Tap finds.

#### How it works

The name screen tells you which output it is. The green input plays on that output. The module starts at OFF, so a new output is silent until you pick an input. On the Speakers, the inputs come from the router of the web page, and MUTE also mutes the router. A limiter of the Tap holds each peak under the CEILING.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Name screen** | Shows the short name of the output, such as SPEAKERS or HDMI 2, and an alarm when a key was not taken. |
| 2 | **Channel bars** | Show the level of each channel of the input, from −60 to 0 dBFS. |
| 3 | **INPUT list** | Selects what the output plays. The last row is OFF, and it never lights. A push on the green row changes nothing. |
| 4 | **SOLO INPUTS: PFL and AFL** | Show the two solo inputs of the module. A lamp is amber while a key of the console holds that bus active. A lamp is green while the module plays that bus in place of its input. |
| 5 | **SOLO IN** | While it is lit, the module plays PFL or AFL when a listen key of the console is in. A push turns SOLO ASSIGN to OFF or to DIRECT. SOLO ASSIGN has one more place, LOGIC, on the circuit board of the module. |
| 6 | **SOLO CLEAR** | Lights while a SOLO, PFL or AFL key is in. One push puts them all out. SOLO SAFE and the solo mode stay. The tooltip names the channels that are on. |
| 7 | **SOLO ASSIGN** | On the circuit board of this module. Sets if the module obeys the solo inputs: OFF, DIRECT or LOGIC. The board also shows which solo input is active and which bus the module plays. |
| 8 | **MUTE** | Silences the module. |
| 9 | **DIM** | Lowers the level by the DIM DEPTH, without a click. Push it again to go back. |
| 10 | **DIM DEPTH** | Sets how far DIM goes: 10, 15, 20 or 30 dB. The start is 20. BACK and NEXT go round the ring, and a push on the screen opens the list. The screen is green while DIM is in. Each M475A keeps its own depth, also after a restart. The group does not show with an older Audio Tap. |
| 11 | **MONO** | Puts left and right together on both sides. |
| 12 | **Level wheel** | Sets the level of the output. It has ten turns from silence to full, and starts at half. Turn it faster for larger steps. A double-click sets half. The ring of lamps shows the level. |
| 13 | **CEILING -6, -12, -18, -24** | Set the highest peak, in dBFS, that this output can get. The start is −12. A second push on -6 changes it to 0, and the key then shows 0. |

#### How to bring sound to the loudspeakers

1. Find the module that shows SPEAKERS.
2. Turn the wheel down.
3. Pick an input in the list.
4. Turn the wheel up slowly.

**Result:** The row is green, the bars move, and the loudspeakers play.

#### How to silence an output before you open a microphone

1. Push MUTE.
2. Make sure that the key lights: it lights only when the Tap has done it.
3. Open the microphone.

**Result:** The output is silent, and there is no feedback.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The output that you need has no module. | The Audio Tap does not find it. | Connect the device and wait some seconds. |
| The bars move, but the output is silent. | MUTE is in, the wheel is down, or the device itself is off. | Push MUTE, turn the wheel up, and look at the device. |
| MONO is in, and the stereo picture is gone. | MONO puts the two sides together. | Push MONO again. |

#### Good to know

- SOLO ASSIGN says if the module obeys the solo inputs. OFF: never. DIRECT: the module plays PFL, else AFL, by itself. LOGIC: an ARMED program of LOGIC says what the module plays. At the start the Cue/HP module is DIRECT and each other output is OFF.
- With SOLO ASSIGN on LOGIC and no ARMED program, the module acts as DIRECT. The face then reads DIRECT: NO PROGRAM.
- An output with no INPUT cannot play a solo. The face then reads NO INPUT: SOLO NOT HEARD.
- A program can ask for MUTE or DIM while a solo is active. Your own MUTE and DIM keys do not change.

### Control Room

#### What it is for

The Control Room module is the monitor section for your loudspeakers. Use it to hear one of four sources with one press and to change between two pairs of loudspeakers. Use it also to check each side and the polarity.

#### How it works

You pick one hardware output as loudspeakers A, and you can pick a second one as B. Only one pair plays at a time. Both pairs use the level, DIM and MUTE of the M475A of loudspeakers A, so B plays at the same level. Each pair has a trim to make them equally loud. The change of pair has no click: the sound fades out, the pair changes, and the sound fades in. A HEAR key plays a flow of the Audio Tap in place of the INPUT. The PFL and AFL of the console still come first. The checks are not kept: after a restart of the Tap each one is off.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Name screen** | Shows the pair that plays: LS A or LS B. It shows NO LS before you pick loudspeakers A, and NO TAP without an Audio Tap. It shows OLDER TAP when the Tap is from before this module. When the Tap did not take a key, it shows an alarm with the reason. |
| 2 | **LS and HP** | Select what the HEAR and CHECK keys act on: the loudspeakers of the control room, or the Cue/HP headphones. |
| 3 | **HEAR windows** | Show the source of each HEAR key. Push a window to pick a flow from the list. The window shows GONE when the key is lit and its flow stopped. |
| 4 | **HEAR 1 to 4** | Play that source in place of the INPUT. Push the lit key again to go back to the INPUT. A key without a source does nothing, and the name screen tells you. |
| 5 | **LOUDSPEAKERS windows** | Show the output of pair A and of pair B. Push a window to pick an output from the list. Pick A first. The window shows UNPLUGGED when the output is away. |
| 6 | **Trim windows** | Show the trim of each pair, from 0 to −20 dB. Push a window to pick a trim. Turn the louder pair down until both pairs are equally loud. |
| 7 | **A and B** | Select the pair that plays. The lit key is the pair that you hear. When that pair is unplugged, the other pair plays. |
| 8 | **MONO** | Puts left and right together on both sides. |
| 9 | **CUT L and CUT R** | Silence the left or the right loudspeaker. |
| 10 | **Ø R** | Turns the polarity of the right side. With MONO you then hear the difference of left and right. |
| 11 | **NORMAL** | Is lit while MONO or a check is on. One push puts them all off. It does not change DIM or MUTE. |

#### How to compare two pairs of loudspeakers

1. Push the window beside A and pick the output of the first pair.
2. Push the window beside B and pick the output of the second pair.
3. Play a programme and push A, then B.
4. Push the trim window of the louder pair and pick a lower value.

**Result:** Both pairs play at the same loudness, and the change has no click.

#### How to find a polarity fault

1. Play a stereo programme with a voice in the centre.
2. Push MONO, then Ø R.
3. Listen: the voice must almost go away.
4. Push NORMAL.

**Result:** With correct polarity the centre goes away in the difference. NORMAL is dark again.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The name screen shows OLDER TAP. | The Audio Tap is from before the control room. | Install a newer Audio Tap. The M475A modules work as before. |
| A HEAR window shows GONE and you hear nothing. | The flow of that key stopped. | Start the source again, or push the lit HEAR key to go back to the INPUT. |
| The sound is on one side only. | CUT L or CUT R is on. NORMAL is lit. | Push NORMAL. |

#### Good to know

- The M475A of an output that is a pair of the control room shows LS A or LS B. The M475A of LS B follows LS A: only its CEILING is its own.

### M498 Bluetooth Module

#### What it is for

The M498 connects Bluetooth devices to this computer, such as headphones or a loudspeaker. Use it in place of the settings of the computer.

#### How it works

The top half has the keys of the radio. The bottom half lists the devices that have a name. A click on the name of a device selects it for PAIR, TRUST and FORGET. The key beside the name connects it. The Audio Tap does the work, and connected headphones then come up on the M475A.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **SCAN** | Looks for devices near the computer. It stops after 60 s. |
| 2 | **RADIO** | Turns the Bluetooth radio on or off. The screen shows NO TAP without an Audio Tap. |
| 3 | **PAIR** | Pairs the selected device. |
| 4 | **TRUST** | Lets the selected device connect without a question, or takes this away. |
| 5 | **FORGET** | Removes the selected device from the computer. |
| 6 | **Device names** | In the bottom half, when a scan found a device. Show each device. Click a name to select it. The tooltip has the kind, the signal and the battery. |
| 7 | **Device keys** | Beside each device name. Connect a device, or disconnect it. A lit key is connected. The first connection also pairs and trusts the device. |

#### How to connect new Bluetooth headphones

1. Put the headphones in pairing mode.
2. Push RADIO until it is lit.
3. Push SCAN.
4. Push the key beside the name of the headphones.
5. Wait some seconds until the key lights.

**Result:** The headphones are connected, and the M475A shows their name at HEADPHONES.

#### How to remove an old device

1. Click the name of the device.
2. Push FORGET.

**Result:** The device goes out of the list. To use it again, you must pair it again.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| SCAN is grey. | The radio is off, or the computer has no Bluetooth. | Push RADIO. When a text tells that there is no Bluetooth, connect an adapter. |
| PAIR, TRUST and FORGET are grey. | No device is selected. | Click the name of a device. |
| Your device is not in the list. | It is not in pairing mode, or the scan stopped. | Start the pairing mode of the device, then push SCAN again. |

#### Good to know

- The first module shows five devices. With more devices, a second module comes, BLUETOOTH 2.

### M431 McCurdy AMP-400 Monitor Amplifier

#### What it is for

The M431 has four monitor channels, each with its own source and level. Use it to keep an ear on four sources at the same time.

#### How it works

Each channel plays one flow of the Audio Tap in this browser. It is silent until you turn its knob, also after a reload of the page. The sound goes to the loudspeakers of this computer. With the jack in, it goes to the headphone output that you selected on the M470W. The browser keeps the sources, the levels and the jacks.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **CHANNEL 1 to CHANNEL 4** | Show the source of the channel. Click the name to pick another flow. The start is the master. |
| 2 | **Loudspeaker grilles** | Glow with the sound that the channel plays. |
| 3 | **Level knobs** | Set the level of the channel up to +6 dB. Fully left is off, and this is the start. |
| 4 | **Headphone jacks** | Move the channel between the loudspeakers and the headphones. Click a jack to put the plug in or out. |
| 5 | **POWER** | Is a picture of a lamp. It is always lit. |

#### How to listen to two sources at the same time

1. Click CHANNEL 1 and pick the first flow.
2. Turn its knob slowly to the right.
3. Click CHANNEL 2 and pick the second flow.
4. Turn its knob slowly to the right.

**Result:** You hear the two sources, and the two grilles glow.

#### How to move one channel to the headphones

1. Select the headphone output on the M470W.
2. Click the jack of the channel.

**Result:** The channel plays in the headphones, and the others stay on the loudspeakers.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The knob is up, but the channel is silent after a reload. | The browser plays nothing before you touch the page. | Turn the knob a little. |
| The name shows NOT HEARD in the list. | The flow does not run now. | Start the sender, or pick another flow. |
| The jack is in, but you hear no difference. | The M470W has no headphone output selected. | Select the headphones on the M470W. |

### M432 McCurdy AMP-100M Stereo Monitor

#### What it is for

The M432 plays one stereo flow and shows its level and its phase. Use it to listen to a programme and to find a stereo fault with your eyes.

#### How it works

The unit takes one flow of the Audio Tap and plays it in this browser. POWER starts it: before that it is silent, and the bars are dark. The bars show the level of the flow, before the knob. 0 is −18 dBFS. The PHASE bar compares left and right: 0° is in phase, 180° is out of phase.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **McCurdy name plate** | Shows the source under the name. Click it to pick another flow. The start is the master. |
| 2 | **LEFT and RIGHT** | Show the level of each side from −20 to +3. The marks over 0 are red. |
| 3 | **PHASE** | Shows one lamp between 0° and 180°. It is dark without a signal. |
| 4 | **Volume knob** | Sets the volume up to +6 dB. It starts at −12 dB, and fully left is off. |
| 5 | **POWER** | Turns the monitor on or off. The lamp is lit while it is on. |

#### How to check the phase of a stereo source

1. Click the name plate and pick the flow.
2. Push POWER.
3. Look at the PHASE bar while the source plays.

**Result:** A lamp near 0° is correct. A lamp that stays near 180° shows that one side has the wrong polarity.

#### How to listen to the programme

1. Click the name plate and pick MASTER.
2. Push POWER until the lamp lights.
3. Turn the knob to the volume that you like.

**Result:** You hear the programme, and LEFT and RIGHT move.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The bars are dark. | POWER is off, or the flow is silent. | Push POWER, and make sure that the flow has sound. |
| The bars move, but you hear nothing. | The knob is fully left. The bars show the level before the knob. | Turn the knob to the right. |
| The sound is thin in mono, and PHASE is near 180°. | One side is out of polarity. | Flip the polarity of one side at the source, for example with Ø on an M425. |
<!-- /made:manual -->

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

The steps of each job are in the [Manual](#manual).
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
| PFL / AFL lamp | PFL IN MONITOR or AFL IN MONITOR while the monitor plays the console's listen bus in place of its source, and SOLO IN PLACE while that mode is on. A press opens the circuit board of the module. |
| Circuit board (Cue/HP) | The signal path of a strip with the four PFL (pre-fader listen) places, one choice for the console, and the SOLO mode: MONITOR ONLY or SOLO IN PLACE. |
| SOLO INPUTS: PFL, AFL | The console's two listen buses as inputs of the module. A lamp is amber while a key of the console holds that bus active (its trigger). A lamp is green while the module plays that bus in place of its INPUT. |
| SOLO INPUTS: SOLO IN | Lit: the module follows PFL and AFL (SOLO ASSIGN is DIRECT or LOGIC). A press turns SOLO ASSIGN to OFF or to DIRECT. At the start Cue/HP is DIRECT and each other output is OFF. |
| SOLO ASSIGN (circuit board) | OFF: the module never changes for a solo. DIRECT: it plays PFL, else AFL, by itself. LOGIC: an ARMED program of LOGIC says what it plays, and may ask for MUTE or DIM while a solo is active; the MUTE and DIM keys of the operator do not change. With no ARMED program the module acts as DIRECT, and the lamp over the bars reads DIRECT: NO PROGRAM. An output with no INPUT reads NO INPUT: SOLO NOT HEARD while a solo is active. |
| SOLO INPUTS: SOLO CLEAR | On every module. Lit while a SOLO, PFL or AFL key of the console is in; one press puts them all out. The tooltip names the channels (SOLO CLEAR: PFL 3, 7; SOLO 12). SOLO SAFE and the SOLO mode stay. |
| MUTE, DIM, MONO | MUTE silences the output (on the Speakers, both the router's path and the Tap's). DIM drops the level by the DIM DEPTH. MONO folds it to mono. |
| DIM DEPTH | A red one-row dot-matrix screen with BACK and NEXT: a ring of 10, 15, 20 and 30 dB (20 at the start). The screen is green while DIM is in. Each M475A has its own depth, and the Tap keeps it. A depth from a control protocol that is not on the ring (for example 12 dB) joins the ring while it is set. An older Tap (no `dim_range` in its answer) cannot set the depth: the group is hidden. |
| CEILING −6 / −12 / −18 / −24 dBFS | The level that the Tap's limiter never lets pass. |

Control room (one module after the M475As; the Tap does the work, `control_room` in `/api/headphones`):

| Control | What it does |
|---|---|
| Name | Yellow dot-matrix screen: LS A or LS B, the pair that plays. NO LS: no loudspeakers picked. OLDER TAP: the Tap has no control room, and the M475As work as before. |
| LS · HP | The target of HEAR and of the checks: the loudspeakers of the control room, or Cue/HP. |
| HEAR 1 to 4 | A window with the flow (a push opens the list of the Tap's flows) and a key. The lit key plays the flow in place of the INPUT; the lit key again goes back. GONE: the flow of the lit key stopped (silence, and the key stays lit). The order of listening: PFL or AFL of the console, then HEAR, then INPUT. |
| LOUDSPEAKERS A, B | A window with the output (a push opens the list), a window with the trim (0 to −20 dB), and the key that plays the pair. Never two pairs at a time. B follows the level, DIM, MUTE and the checks of A; each pair keeps its own CEILING. When the Speakers become pair A, the level of the page's router joins the Tap's level one time, and one wheel then sets the level. |
| MONO, CUT L, CUT R, Ø R | The checks. Ø R turns the polarity of the right side; with MONO you hear left − right. They are not kept over a restart of the Tap. |
| NORMAL | Lit while MONO or a check is on. One push clears them. DIM and MUTE stay. |

`mountPreselectRow(host)` (web/preselect-row.ts) puts the HEAR 1 to 4 keys and the LS A / LS B keys as one row in any
element, for a meter bridge. It needs nothing else from the page.

MUTE, DIM, DIM DEPTH, MONO, CEILING and the Tap's INPUT keys wait for the Tap: a dashed edge while the request is out, lit only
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
GET  /api/headphones  {level, ceiling_db, follow, source, mute, mono, dim, dim_db, dim_range, soft_start, sources,
                       headphones, peak_db,
                       outputs: [{sink, label, card, card_name, level, ceiling_db, source, mute, mono, dim, dim_db,
                                  hears, feeding, ramping, peak_db, source_db}]}
POST /api/headphones  {"level": 0-1, "ceiling_db": -24…0, "follow", "source": bus, "mute", "mono", "dim",
                       "dim_db": -30…-10, "soft_start"}   (Cue/HP)
POST /api/headphones  {"sink": "<output>", "level", "ceiling_db", "source": bus | "" (off), "mute", "mono", "dim", "dim_db"}

The solo input (Cue/HP, and each output with "sink"):
GET  /api/headphones  "solo_assign": "off" | "direct" | "logic",
                      "solo": {"control": null | "off" | "pfl" | "afl", "heard": null | "pfl" | "afl",
                               "by": "off" | "direct" | "logic" | "fallback", "pfl", "afl", "dim", "mute"}
POST /api/headphones  {"solo_assign": "off" | "direct" | "logic"}          saved; not in a snapshot
POST /api/headphones  {"solo_control": "off" | "pfl" | "afl", "solo_dim": false, "solo_mute": false}
                      one whole request of an ARMED program of LOGIC; kept in memory only; each other client gets 400

GET  /api/bluetooth   {available, reason?, controller, scanning, scan_left, devices: [...], events: [...], dry_run}
POST /api/bluetooth   {"scan": bool} | {"power": bool} | {"address", "action": "connect"|"disconnect"|"pair"|"trust"|"untrust"|"forget"}
```

- DIM DEPTH (`dim_db`): any number from −30 to −10 dB. A number outside is an error and changes nothing (a clamped
  `20` would silently become −10). A file from before the depth loads as −20; a saved value outside is clamped.
- DIM does not click. The Cue/HP feed glides to each new gain in 10 ms (DIM, MUTE and the wheel). A hardware output
  moves its volume in steps of at most 2 dB, from one thread for each output (`output_volume.rs`, the only place
  that sets an output's volume): MUTE acts first, the newest wish wins between two steps, and the wheel goes at once.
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
<summary>71 public items</summary>

| Public item | What it does |
|---|---|
| `const NORMAL_MATRIX: [f32; 4] = [1.0, 0.0, 0.0, 1.0]` | The matrix of no check: left to left, right to right. |
| `fn check_matrix(settings: &Settings) -> [f32; 4]` | Gives the gains of the checks of an M475A: [left out from left in, left out from right in, right out from left in, right out from right in]. |
| `fn any_check(settings: &Settings) -> bool` | Tells if a check is on: MONO, CUT L, CUT R or the polarity of the right side. |
| `fn normal(settings: &mut Settings)` | Clears MONO and the checks. |
| `struct MatrixGlide` | The check matrix of a feed, gliding to each new set of gains in 10 milliseconds. |
| `fn new(matrix: [f32; 4]) -> Self` (`MatrixGlide`) | Makes a matrix that rests at `matrix`. |
| `fn toward(&mut self, matrix: [f32; 4])` (`MatrixGlide`) | Sets the matrix to reach in 10 milliseconds. |
| `fn frame(&mut self, left: f32, right: f32) -> (f32, f32)` (`MatrixGlide`) | Gives one stereo frame through the matrix, and moves the matrix one step. |
| `const TRIM_MINIMUM: f64 = -20.0` | The lowest trim of a pair of loudspeakers, in decibels. |
| `const TRIM_MAXIMUM: f64 = 0.0` | The highest trim, in decibels. |
| `struct ControlRoom` | The control room, as headphones.json keeps it. |
| `fn is_set(&self) -> bool` (`ControlRoom`) | Tells if loudspeaker A is picked. |
| `fn place_of(&self, sink: &str) -> Option<usize>` (`ControlRoom`) | Gives the place of `sink` in the room: 0 = A, 1 = B, None = not a loudspeaker of the room. |
| `fn playing_now(&self, present: &[String]) -> Option<usize>` (`ControlRoom`) | Gives the pair that plays now: the chosen one while its output is there, else the other while that is there. |
| `fn feed_open(&self, sink: &str, present: &[String]) -> bool` (`ControlRoom`) | Tells if the feed of `sink` may sound: it is not in the room, or it is the pair that plays now and the room is not in the middle of a change. |
| `fn effective(room: &ControlRoom, outputs: &BTreeMap<String, OutputSettings>, sink: &str) -> Option<Settings>` | Gives the settings that count for the M475A of `sink`: its own, or, for loudspeaker B of the control room, those of A with B's own CEILING. |
| `fn ramp_decibels(elapsed_seconds: f64, knob: f64) -> f64` | Gives the gain of a feed `elapsed_seconds` after it started, in decibels: SAFE_DECIBELS fades up to the knob in RAMP_SECONDS. |
| `struct Limiter` | A peak limiter: instant attack, about 150 milliseconds of release, then a hard clamp at the ceiling. |
| `fn new() -> Self` (`Limiter`) | Makes a limiter at unity gain. |
| `fn frame(&mut self, left: &mut f32, right: &mut f32, ceiling: f32)` (`Limiter`) | Limits one stereo frame in place to `ceiling` (linear). |
| `struct GainGlide` | A gain that moves to its target in GLIDE_SECONDS, one small step for each frame. |
| `fn new(gain: f32) -> Self` (`GainGlide`) | Makes a glide that rests at `gain`. |
| `fn toward(&mut self, target: f32)` (`GainGlide`) | Sets the gain to reach in GLIDE_SECONDS from now. |
| `fn jump(&mut self, target: f32)` (`GainGlide`) | Sets the gain at once. |
| `fn next_gain(&mut self) -> f32` (`GainGlide`) | Gives the gain of the next frame, one step nearer the target and never past it. |
| `fn present(&self) -> f32` (`GainGlide`) | Gives the gain now, and moves nothing. |
| `fn largest_step(distance: f32) -> f32` (`GainGlide`) | Gives the largest change of the gain between two frames, for a glide over `distance`. |
| `struct Wish` | What an output's volume must be: the volume in decibels (None: off, the bottom of the wheel), the mute, and whether the move may glide. |
| `fn volume_steps(from: f64, to: f64) -> Vec<f64>` | Gives the volumes of a glide from `from` to `to`, in decibels: each at most STEP_DECIBELS from the one before, and the last is exactly `to`. |
| `enum Command` | One call to the sound server. |
| `struct Mover` | What the output's thread knows of its output: the volume and the mute that it last set. |
| `fn step(&mut self, wish: &Wish) -> Option<Command>` (`Mover`) | Gives the next call toward `wish`, and counts it as done. |
| `fn plug()` | Plugs the M475As into the host: the plugin, the parameters and the headphones service. |
| `const PRESELECTS: usize = 4` | The number of pre-selects. |
| `trait FlowSource` | Where the sound of a flow comes from. |
| `struct HearReader` | The reader of one flow for one feed: it follows the writer, one block at a time. |
| `fn new(flow: &str) -> Self` (`HearReader`) | Makes a reader of `flow`. |
| `fn flow(&self) -> &str` (`HearReader`) | Gives the flow that it reads. |
| `fn stopped(&self) -> bool` (`HearReader`) | Tells if the flow stopped: no new sound for STOPPED_BLOCKS blocks, or the flow is gone. |
| `fn block(&mut self, source: &dyn FlowSource, out: &mut [(f32, f32)])` (`HearReader`) | Fills `out` with the next stereo frames of the flow. |
| `struct HearMix` | The pre-select of one feed: the reader of the flow that it hears, the link of the paths, and the two gains of the change (the input goes down while the flow … |
| `fn new() -> Self` (`HearMix`) | Makes the pre-select of a feed that hears its input. |
| `fn stopped(&self) -> Option<(&str, bool)>` (`HearMix`) | Tells if the flow that this feed reads stopped: (flow, stopped). |
| `fn block(&mut self, wanted: Option<&str>, sink: &str, source: &dyn FlowSource, count: usize)` (`HearMix`) | Prepares one block of `count` frames. |
| `fn frame(&mut self, index: usize, input: (f32, f32)) -> (f32, f32)` (`HearMix`) | Gives frame `index` of the block: the input and the flow, each by its gain. |
| `struct Phones` | A connected pair of headphones. |
| `fn find(sinks: &[Value]) -> Vec<Phones>` | Gives the headphones among `pactl -f json list sinks`: Bluetooth outputs, and ALSA (Advanced Linux Sound Architecture) outputs on a headphones port. |
| `fn sink_volume_argument(settings: &Settings) -> String` | Gives the raw pactl volume of a hardware output from its M475A: the wheel (knob_decibels, the bottom off) and DIM by its own depth. |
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
| `const DIM_DECIBELS: f64 = -20.0` | The drop of DIM at the start, in decibels. |
| `const DIM_MINIMUM: f64 = -30.0` | The deepest DIM, in decibels. |
| `const DIM_MAXIMUM: f64 = -10.0` | The shallowest DIM, in decibels. |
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
| `dimDepthOptions(current)` | [web/headphones-module.ts](web/headphones-module.ts) | Gives the states of the DIM DEPTH ring. |
| `class HeadphonesModule` | [web/headphones-module.ts](web/headphones-module.ts) | One M475A module: Cue/HP (no `sink`) or the M475A of one hardware output. |
| `class M475aBank` | [web/m475a-bank.ts](web/m475a-bank.ts) | The bank of M475As. |
| `mountMcCurdyAmplifiers(bay)` | [web/mccurdy-amplifiers.ts](web/mccurdy-amplifiers.ts) | Puts the M431 (AMP-400) and the M432 (AMP-100M) at the end of the MONITORING bay and starts them. |
| `class MonitorView` | [web/monitor-view.ts](web/monitor-view.ts) | The MONITORING bucket view. |
| `bindSoftStart(box)` | [web/soft-start.ts](web/soft-start.ts) | Connects the Soft start check box to the Tap's `soft_start`: each M475A fades up from −40 decibels. |
| `const TURNS` | [web/wheel.ts](web/wheel.ts) | The number of turns from silence to full. |
| `const accel` | [web/wheel.ts](web/wheel.ts) | Gives the acceleration for a speed (turns a second, smoothed). |
| `const LEDS` | [web/wheel.ts](web/wheel.ts) | The number of lamps in the LED ring: 25 lamps over 270° (7 o'clock to 5 o'clock), lit up to the level. |
| `const wheelArt` | [web/wheel.ts](web/wheel.ts) | Gives the drawing of the wheel. |

`data-*` handles (the code looks for them): `data-bt`, `data-hp-ceil`, `data-hp-ch`, `data-hp-key`, `data-hp-sink`, `data-hp-src`, `data-key`, `data-mark`, `data-mc-bar`, `data-mc-flow`, `data-mc-flow-name`, `data-mc-glow`, `data-mc-jack`, `data-mc-model`, `data-mc-phase`, `data-mc-power`, `data-row`, `data-sig`, `data-step`, `data-step-dir`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-homage`, `data-mc-channel`, `data-rack-units`, `data-title`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-headphones` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/SUB MODULE - Monitor.WBSps.ca`. It builds there, and alone in a clone of this repository. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-headphones = { path = "../../SUB MODULE - Monitor.WBSps.ca/rust/headphones" }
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
cargo test --manifest-path rust/bluetooth/Cargo.toml

cargo test --manifest-path rust/headphones/Cargo.toml
cargo run --manifest-path rust/headphones/Cargo.toml --example use_it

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
- **As a face**: the XTM mounts this repo as `SUB MODULE - Monitor.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/app.ts`):

  ```ts
  mountLazy(monitorStageElement, () => import('../SUB MODULE - Monitor.WBSps.ca/web'), (loaded, element) => new loaded.MonitorView(element, { links: webRouter?.monitorLinks() }).build());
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
| `rust/headphones/src/listen.rs` | The reader of the console's PFL or AFL bus in a feed, with its crossfade |
| `rust/headphones/src/solo.rs` | The solo input: SOLO ASSIGN, the request of a LOGIC program, and the join of MUTE and DIM |
| `web/solo-words.ts`, `web/solo-assign.ts` | The words of the solo inputs on the face, and SOLO ASSIGN on the circuit board |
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
