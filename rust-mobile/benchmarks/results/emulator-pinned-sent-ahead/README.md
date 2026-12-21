# Pinned playback queue and submitted audio

The timeline's pinned playback summary now shows the handoff queue and the number of later sentences with audio sent to the player on separate lines from the sentence position. The two counts remain separate because streamed sentences can appear in both; either can represent partial audio. The expanded details retain their explanation.

On a disposable 320 × 640 dp Android 15 x86_64 emulator using ARM translation and silent output, a synthetic Sky book reached [playback preparation](playback.png), where `0 queued · 0 sent ahead`, the timeline and player controls were visible. The crash buffer was empty. This run did not capture nonzero counts, exercise the details toggle, establish audio continuity or test a physical device. Simultaneous notices left little reading space and one notice was clipped without an obvious scroll cue; that layout needs further work.

Twenty-eight host queue/timeline tests passed, including separate display of the two counts and queue overlap handling. The normal Android release and offline Gradle builds passed, as did APK asset, ZIP integrity and signature verification. APK SHA-256: `00904b4ab1a686f2777dc0bb9cfda403e52c2e009fa1b6ec0abed9fd17553e5c`. The existing Cargo caches were reused; this build was not installed on the Moto.
