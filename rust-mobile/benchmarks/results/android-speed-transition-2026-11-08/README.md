# Isolated live-speed transitions on an emulator

On 2026-11-08, an Android 15 x86-64 emulator with ARM64 translation and audio
output disabled ran four debug-only AudioTrack probes. The probe requested a
live speed change after observing a playback head of at least 6,000 frames,
read back Android's parameters, then paused 250 ms, resumed and waited for
the playback head to reach all 72,000 submitted frames. Source PCM was 24 kHz
mono f32 tone and pulses, SHA-256
`5fdf5219a1ae16d4adc7fba3c466c3e9e3dbd1ce0863fdffc231cdd74f997ceb`.
Each row is a single run; host load, OS/model caches and thermals were not
controlled. The probe APK SHA-256 was
`30cd18a2b6c97a4478062b2525a18ea2b6d0b6485a2d342423d11c8198e0d302`.

| Requested transition | Run ID | Head / timestamp frames immediately before setter | Head / timestamp frames after readback | Paused-head change |
| --- | --- | --- | --- | ---: |
| 1× → 2× | `024b2233-14d9-445b-816d-abbc17856007` | 6,528 / 4,356 | 6,528 / 4,356 | 1,089 |
| 2× → 1× | `242a2ea6-48fa-48ec-af24-4d1125151e58` | 7,161 / 1,746 | 7,161 / 1,746 | 544 |
| 0.5× → 1.5× | `d2d9219a-6abb-4a4d-be18-d847bfacede6` | 6,106 / 4,775 | 6,106 / 4,775 | 0 |
| 1.5× → 0.5× | `749b92b6-76fb-4ed4-b44a-2f4fea6ae309` | 7,314 / 3,916 | 7,314 / 3,916 | 0 |

All setters returned and read back the requested target speed, pitch 1 and
`AUDIO_FALLBACK_MODE_FAIL`; the final head and submitted counts were both
72,000. The head and timestamp samples differ at each transition, while the
immediate before/after timestamp is unchanged. Neither observation identifies
the source frame or acoustic instant where the speed change became effective.
Consequently these results do not justify treating parameter readback as an
exact word-highlight or sleep-accounting boundary. Paused-head changes were
also seen in the [fixed-speed probe](../android-speed-probe-2026-11-08/README.md).

Every run recorded an underrun-count increase of one, which may include
startup and does not establish audible gaps. No sound was heard or captured;
these data cannot establish perceived pitch, naturalness, synchronization,
output latency, route behavior, sleep/seek correctness or performance on
physical phones. The JSONL files retain the run-ID-filtered head/timestamp
samples and results. The debug probe is isolated and does not enable playback
speed in the app; see the [probe instructions](../../playback-speed/README.md).

The emulator's installed APK and the local debug APK were restored and matched
SHA-256 `438aa10e6081ea43d393545ce5743377fc98fc700a6c8633d1e1b93f4c761daf`.
The staged JNI library remained
`3dae2f442032045598f4b1d86fa6f06164f5fe22fe388ad3650995f3e9cef688`;
rotation settings were restored to accelerometer `1`, user rotation `0`.
