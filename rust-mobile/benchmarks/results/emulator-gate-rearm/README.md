# Rearming a held chapter fence

An Android 35 x86-64 emulator with ARM translation, audio disabled, and
720 × 1604 / 280 dpi used the two-chapter fixture from
`emulator-chapter-fence-races` and workspace Leokani/eSpeak assets. The
experimental Sky and chapter-fence builds were not installed on the Moto.

In the first build (`aa72fe39347829b5bf3a8b547aaadcb96994f0386793f227d9be5a2e08b63601`),
a log listener armed chapter sleep, paused during the fence drain, switched the
timer off and back to Chapter, and observed the [new revision](before-resume.log).
After Resume, the playback head stalled, and a later logcat inspection showed
the 20-second fallback release the next chapter. The saved
`after-first-resume.log` was captured before that fallback, so it does not
contain the warning itself.

The second build (`dd03564ee416a77837eb4d96ddc4ef6ae566e78c9154ba608121011b52b7357a`)
retried short-output preparation after a pause, using the remaining frames for
the experimental boundary. In one repeated run it recognized the newer timer,
drained to the boundary and [paused in First](retry-boundary.png), then logged
the [next-chapter Begin after a second Resume](retry-after-second-resume.log)
and reached [book completion](retry-finished.png). A separate disarm-only run
logged [the hold](disarm-held.log), then [release after Resume](disarm-resumed.log).
Thirteen gate model tests and the host short-stream decision test passed; the
experimental Android build succeeded. The normal APK and native library were
restored after testing.

These are single silent-emulator observations. The runtime still has a race if
a timer is rearmed after the edit helper decides to release, a bounded fallback
for unavailable or stalled platform state, and best-effort behavior for late
arms. The short-tail helper's threshold request is not proof that a real
AudioTrack accepted the requested threshold. Audible continuity, word timing,
pause/edit races, route changes, lifecycle and physical devices remain
unverified. The experiment stays disabled by default.
