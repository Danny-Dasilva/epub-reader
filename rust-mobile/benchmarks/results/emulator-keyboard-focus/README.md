# Keyboard focus and reader shortcuts

The Android reader now leaves its reader-wide keyboard shortcuts alone while a
GPUI focus handle is active. This lets a focused control receive its keys.
Search, settings and the speed selector already suppress the reader shortcuts.
Escape continues to close the open panel.

On a disposable silent Android 15 x86-64 emulator with ARM translation at
320 × 640, the normal APK SHA-256
`1c3d6df5f0dd49553f03c10e8d5603316f96ee2e1f1b6fa2fe0171aa553d0df5`
opened a synthetic 24-sentence book. The UI Automator test sent D-pad Down:
without a focused control the chapter slider advanced from 1 to 2; after an
accessibility Focus action on the slider, another Down left it at 2. The test
reported its explicit `FOCUS_TEST_PASS` marker and `OK (1 test)` and the sampled
crash buffer was empty. The initial test package lacked a compatibility shim
and aborted before running the test; `aborted-run.txt` preserves that output.

This validates one focused slider and an unfocused shortcut in a silent emulator,
not all hardware keyboards, focused controls, TalkBack, audio or physical-device
behavior. The Moto was not connected. The test jar must contain both the test
classes and the `android.test.RepetitiveTest` shim from the timeline-a11y test;
`run.py` expects it at `/tmp/narrator-focus-test/test.jar`.
