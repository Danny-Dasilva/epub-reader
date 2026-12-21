# Leokani timing preference during playback

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`ee11801354c1b2bd017861661e31b89ea9b24685e933ed89e66f3bd292b5074a`.
The synthetic EPUB came from `../emulator-chapter-fence-races/fixture.epub`;
local Leokani and eSpeak assets were staged inside the disposable app.

With Leokani explicitly selected, the [preloader](preload-corrected.png)
prepared sentences and [playback](playing-before.png) showed word highlighting.
The setting was switched off and, in a second playback run, back on
([setting](toggle-live.png)). Media-session snapshots immediately before and
after the second toggle both show the same session and PLAYING state
([before](session-before.txt), [after](session-after.txt)); the reader later
showed [playback in the next chapter](live-after-toggle2.png). The preference
was persisted as enabled. The sampled [event buffer](events.txt) showed no
crash or ANR events.

The emulator had audio disabled, so this does not prove audible continuity,
highlight accuracy or a complete absence of short stalls. It does not cover
Auto voice resolution, a toggle during stopped preparation, model failures,
or a physical phone. This candidate was not installed on the Moto.
