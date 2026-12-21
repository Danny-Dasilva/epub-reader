# Android search input emulator check

On 2026-11-08, the normal debug app ran on an Android 15 x86-64 emulator with
ARM64 translation and audio disabled, using an existing synthetic book. The
previous build rendered on-screen keyboard input in a very light color on a
white field ([before-contrast.png](before-contrast.png)). After setting the
search field's foreground and background explicitly, the updated normal APK
(SHA-256 `127253e9cb05820cdbbdb3b59e24ffbff29716390a8a3c070fe85cf1d4dd59d3`) rendered the
entered character dark on white ([after-contrast.png](after-contrast.png)).

Typing `el` on the on-screen keyboard and submitting displayed matching results
([results.png](results.png)); selecting the first result moved the reader to
chapter 1 ([selected.png](selected.png)). In this emulator, `adb shell input
text` alone did not enter text into this IME-backed field; taps on the actual
on-screen keyboard did. No defect in normal on-screen character entry was
established. The query also exposed that many results pushed the playback
controls below the display, which was subsequently addressed separately.

A later run used the normal APK SHA-256
`327102fcf238e9381e590a54918b40af057470d5661c2ee329ffbc3780aec69e`.
With playback active and the 15-minute timer armed, `el` produced six results
within a bounded region, leaving playback controls visible
([bounded-results.png](bounded-results.png)). A swipe moved that region to
later results ([scrolled-results.png](scrolled-results.png)). Selecting a
visible result stopped playback at the selected location while the 15-minute
timer remained displayed ([selected-with-timer.png](selected-with-timer.png)).
The exact remaining time and eventual cutoff were not measured. More than
eight results and landscape/small-screen layout were not exercised. These are
functional emulator observations, not physical-device keyboard, accessibility,
audio, or timing validation.
