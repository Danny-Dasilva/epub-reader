# Compact playback queue with a backlog

On a disposable Android 15 emulator (640 × 1280, 320 dpi, audio disabled),
the synthetic `../emulator-sky-live/fixture.epub` was prepared with the bundled
Sky voice and without the optional timing model. The stopped reader reported
four of four sentences prepared and retained. Playback was started, then the
track was used to seek to the beginning and playback was immediately paused.

The pinned row showed **3 queued**, matching the detailed status (`paused.png`).
After the details were scrolled, the pinned count remained visible and the
details reported three fully generated sentences in the playback queue
(`paused-scrolled.png`). Resuming showed the same initial count (`resuming.png`)
and the next captured state showed playback finished (`resumed.png`). No
intermediate queue decrement was captured, so this does not prove the rate or
correctness of every transition. Audio and word-timing accuracy were not tested.

The emulator ran debug APK SHA-256
`c5ad05b014a47f7186a8680f82d35354d21d73c00797a99e70ab11e3e82b09ea`.
This does not establish behavior under real output routes, long chapters,
screen readers or on a physical device.
The emulator exited with code 134 after being interrupted for cleanup, after
the captured checks had completed.
