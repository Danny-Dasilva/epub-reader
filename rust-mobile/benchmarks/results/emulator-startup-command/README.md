# Playback commands during service startup

Android play/pause commands now include the UI session's job ID. The service
rejects a command if it belongs to another job. When the current session has
not registered yet, the reader replaces the starting session at the selected
sentence in the requested paused or playing state. Job IDs are held in a
session-owned atomic, so reading the ID does not block on timeline sampling and
an older worker cannot publish into a replacement session.

Three playback-command host tests and the Java playback-job gate host test
passed. A diagnostic APK (`02010ad8b2677fcf9a1f673a4cffafdf55d93ff8738a2e9536b6b10a3d4d57a1`)
inserted a three-second delay before job registration. On a disposable silent
Android 15 x86-64 emulator with ARM translation, local Leokani/eSpeak assets,
and a 24-sentence synthetic book, a rapid Play → Pause → Resume sequence
advanced to sentence 2 with the play control in the playing state. Three
registration-delay log entries were observed. The final test emitted
`STARTUP_COMMAND_PASS` and `OK (1 test)`; the sampled crash buffer was empty.
The [earlier run](first-test-result.txt) used a timeline-lock-based job lookup;
the final implementation uses the session-owned atomic.

The regular release and debug-signed APK were rebuilt without the diagnostic
delay, and packaged assets were verified. Its SHA-256 is
`fb0b84884bd2c5f5ad4e1195c94a727d5b4ac812b85fdee260ebe50e0af0d2b7`.
A separate [normal-build pause/resume retry](../emulator-startup-command-normal-retry/README.md)
passed after its first emulator failed to boot under a temporary-storage quota.
These tests do not cover every stale-job interleaving, sleep timer, audio focus,
device lifecycle, audible continuity or the disconnected Moto.
