# Queue display with a duplicated heading

On 2026-11-11, APK SHA-256
`f924192221d03a8a79916558b543b0f54e7d5ec81e1f09924a532bd587e99ae7`
ran in an audio-disabled Android 15 x86-64 emulator with ARM translation, at
720×1604 and 280 dpi. The synthetic EPUB in
`../emulator-chapter-fence-races/fixture.epub` has a duplicated chapter
heading and ten reader sentence positions, of which nine are speakable. The
Leokani model and pronunciation assets came from the existing
`prototypes/android-binder99-trace/gradle/app/src/main/assets` workspace
directory; model SHA-256 was
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`.

The stopped reader showed 1/9 prepared, 7 queued and one preparing
([first](preload.png)), then 4/9 prepared, 4 queued and one preparing
([later](preload-later.png)). After Play, the timeline showed chapter progress,
7/9 prepared, one queued and five in handoff ([playback](playback.png)).
Handoff and prepared counts can overlap, so they must not be added together.

The snapshots were taken after startup and do not directly capture the brief
case where a duplicate heading remains in a pending range; host tests cover
range clipping. Audio was disabled. This does not prove audible continuity,
highlight accuracy, physical-device behavior, all scheduler races or full
web parity.
