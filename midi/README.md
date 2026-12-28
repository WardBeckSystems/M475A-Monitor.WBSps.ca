# MIDI 2.0 profile: Monitor.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `tools/midi2_profiles.py`; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## bluetooth (bucket CONTROL, 19)

Profile `7D 00 00 13 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

| Parameter | Kind |
|---|---|
| none published | |

## headphones (bucket MONITORING, 9)

Profile `7D 00 00 09 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

| Parameter | Kind |
|---|---|
| `headphones/ceiling` | number |
| `headphones/dim` | bool |
| `headphones/follow` | bool |
| `headphones/input` | enum |
| `headphones/level` | number |
| `headphones/mono` | bool |
| `headphones/mute` | bool |
| `headphones/soft_start` | bool |
