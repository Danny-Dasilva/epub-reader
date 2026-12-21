# Timeline drag during playback

A silent Android 35 emulator with ARM translation and the existing Leokani
model ran the normal APK
`4d03390a4644f8106ebd33ed0134f6c31433610e0c123a33de8ecb796bfeeaa0`.
The ten-sentence first chapter came from
`emulator-chapter-fence-races/fixture.epub`.

During playback, a slow drag showed a [sentence-seven preview with its
retained-audio state](during.png), while the displayed playback position
continued advancing. Releasing near the right edge selected
[sentence ten](after.png). In a second run, injected DOWN and MOVE events
showed a [sentence-ten preview](cancel-during.png); an injected CANCEL
removed the preview and playback [continued at sentence three](cancel-after.png)
instead of seeking to the previewed sentence. The initial state for the first
and second runs is in [before](before.png) and [cancel-before](cancel-before.png).

These are single gestures on a silent emulator. They do not establish
acoustic behavior, all gesture races, physical-device input, accessibility,
other screen sizes or complete timeline parity. The APK was not reinstalled
on the Moto for this check; it is the build installed in the prior validation.
