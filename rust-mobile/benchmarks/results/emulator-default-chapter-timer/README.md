# Normal and experimental chapter-end timer

An audio-disabled Android 35 x86-64 emulator with ARM translation at 720 × 1604
and 280 dpi used the local Leokani and eSpeak assets and the synthetic two-chapter
[fixture](fixture.epub), SHA-256
`cc11303a92c08ecf0c1c18dc3b37274277fcc001d9201518da7b0a1e558540da`.
The first chapter has a heading and two short prose sentences. Both trials
armed Chapter while stopped and started playback in chapter one.

The normal APK `da77d2d29199951b836a5e4fb9b565c390e553f82ee2c137887af851cb6e82d5`
showed the [armed timer](armed.png) and, after playback, was
[paused in chapter two](boundary.png), at sentence 2 of 3. This establishes a
visible boundary-parity failure for this case; the screenshot does not measure
the amount of next-chapter sound presented.

The opt-in experimental-fence APK
`4c08b59bec16a9346b4e2f3d128b3f8678cfa1b38daf98a716ca2f97a504485a`
was installed over it in the disposable emulator. With the same fixture and an
[armed timer](experimental-armed.png), it [paused at the end of chapter one](experimental-boundary.png).
After Resume it [completed chapter two](experimental-resumed.png). The
[diagnostic log](experimental-resume-log.txt) records the fence waiting at
frame 156600, its boundary pause, then the next-chapter Begin after Resume.
The two trials shared emulator state and were not controlled performance tests.

The experimental fence remains disabled by default: the prior
[rearm investigation](../emulator-gate-rearm/README.md) documents a remaining
edit/rearm race and fallback paths. These single silent-emulator observations do
not establish acoustic boundaries, repeated race behavior, background or route
changes, or physical-phone behavior. Neither build from this comparison was
installed on the Moto, and the prior normal build artifacts were restored.
