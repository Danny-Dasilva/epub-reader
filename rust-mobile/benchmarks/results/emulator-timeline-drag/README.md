# Timeline drag smoke test

On 2026-11-11, APK SHA-256
`c196c29336b729b16bc6df925ba723ab18c68c3cc922eb78a2af7c841517f1ac`
ran on an audio-disabled Android 15 x86-64 emulator using ARM translation,
at 720×1604 and 280 dpi. The synthetic EPUB was
`../emulator-chapter-fence-races/fixture.epub`, SHA-256
`2e51011218bbb245525136bb4a20eb82f9069d90f8daefd54e906572a378ebc4`.

Starting from sentence 1 of 10 ([before](before.png)), a slow left-to-right
drag displayed “Seek 7 of 10 · Not prepared” while chapter progress remained
0% ([during](during.png)). Releasing near the right end selected sentence 10
and showed 90% chapter progress ([after](after.png)). Tapping near the left
end returned to sentence 1 and 0% ([start](start.png)). The chapter was not
playing and no speech model was installed, so the seek attempted playback
and showed the missing-model status.

This does not establish audible seek behavior, cancellation, drag behavior
during playback or preparation, accessibility, other sizes, or physical-device
performance. It is not a complete timeline or UX parity test.
