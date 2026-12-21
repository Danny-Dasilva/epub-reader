# Isolated AudioTrack speed probe: emulator observations

On 2026-11-08 an Android 15 x86-64 emulator with ARM64 translation and audio
output disabled ran two ordered passes at 0.5×, 1×, 1.5× and 2×. Each run
created an independent debug-only track and submitted the same 72,000 frames
of 24 kHz mono f32 tone and periodic pulses, SHA-256
`5fdf5219a1ae16d4adc7fba3c466c3e9e3dbd1ce0863fdffc231cdd74f997ceb`
(little-endian f32). One 250 ms pause was requested in each run. The first
pass used APK `c42bf6f3e187da96ec006f8829d6214bf36e1657ee2c963a56012316579a96cd`;
its result only recorded the drain condition as a boolean. The second pass used
APK `2350f00033c75ae5c97362cb3540cfd6c9ad3fee033f4a5c9e921ac511512e2a`
and additionally recorded the drain head and submitted frames. A Rust release
build overlapped the second pass; host load, thermals and system caches were
not controlled.

| Speed | Second-pass run ID | Applied speed / pitch | Head / submitted at drain | Elapsed including pause (ms) | Head movement between paused snapshots |
| --- | --- | --- | --- | ---: | ---: |
| 0.5× | `cede295b-adb1-4eaa-805c-b3157fb2ed79` | 0.5 / 1 | 72,000 / 72,000 | 6,461 | 0 |
| 1× | `eed999eb-fcf6-44fc-abb4-6c31b5942d2b` | 1 / 1 | 72,000 / 72,000 | 3,506 | 544 |
| 1.5× | `28624fa3-e57c-4dc5-a093-29d51a318087` | 1.5 / 1 | 72,000 / 72,000 | 2,505 | 0 |
| 2× | `32452f7c-9efe-4040-b23c-67dfe90f5864` | 2 / 1 | 72,000 / 72,000 | 2,031 | 1,083 |

The paused head changes at 1× and 2× were observed in both passes, despite
both snapshots reporting `PLAYSTATE_PAUSED`; they are a reason to investigate
the transition, not proof of precisely when or where sound was presented.
`getTimestamp` was sampled only while playing; full run-ID-filtered samples
and summaries are in the JSONL files. The reported underrun count increased
from zero to one in every run, potentially including startup; it does not
identify audible gaps or their duration. The trace samples and logging add
work. These small uncontrolled results do not establish elapsed-time precision,
phone performance, output latency, pitch preservation, perceived quality,
acoustic word synchronization, or sleep/seek correctness. No audio was heard
or independently captured, and the head-based drain is not acoustic proof.

The [probe instructions and further measurement plan](../../playback-speed/README.md)
describe how to reproduce this. The previously installed and locally built APK
were restored and verified against SHA-256
`195408e65f98d5559c77c462554d0605842c5d4ce546957bbd9e625ff344e6c4`;
the staged JNI hash remained
`aa8cf4e348e5fa510e19b1d6f445a279e44ae7da1184fe26df477eaa0a883560`.
Rotation settings were restored to accelerometer `1` and user rotation `0`.
