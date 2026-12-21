# Accessibility scroll and follow during playback

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation and
a 320 × 640 viewport ran experimental accessibility APK SHA-256
`7131e655887205a3ceb3674cd5eb4189626749433e0460f4e941c609353563a9`.
The synthetic parsed [book](book.json) used local Sky and eSpeak assets,
silent output, and precise word timing disabled. The
[UI Automator test](ReadingFollowPlaybackTest.java) started playback, waited
until the app's Android media session reported PLAYING and a positive
position, scrolled the book through an accessibility action, observed
`Resume follow` for three seconds, activated it, and observed `Follow on`
while playback remained active. The [output](test-result.txt) records the
pass; the sampled crash buffer was empty.

Earlier attempts are retained. A numbered Leokani fixture reported unprepared
sentences and its test ended without a result
([record](failed-leokani/test-result.txt)). A longer Sky fixture with precise
timing enabled was still preparing word timing at the 90-second test deadline
([capture](failed-sky-alignment/after.png)); the corresponding timing-disabled
run was still preparing speech at the deadline
([capture](failed-sky-long/after.png)). These are emulator observations, not
physical-device benchmarks. A short Sky run later reached playback, but the
test's search for the visible `Playing.` text failed despite a positive playing
media-session position ([record](failed-status-selector/test-result.txt),
[screen](failed-status-selector/live.png)); the passing test uses the media
session rather than that selector.

The normal build still disables the experimental accessibility bridge. This
silent test does not validate word-level following, acoustic quality, spoken
TalkBack, long-book performance, lifecycle races or physical-device behavior.
The private emulator and ADB server were stopped afterward.
