# Android saved audio in chapter readiness

November 19, 2026

The stopped Android reader now includes confirmed disk audio in chapter TTS coverage. It shows the number of saved sentences alongside the number ready in the working cache. Held seeks identify **Saved audio**, including when the target is before the playhead. The track still shows reading position before that playhead. The background preparation worker checks bounded file metadata when the saved inventory changes. Drawing the track and holding a seek use the published snapshot. [Updated timeline](../../../target/saved-readiness-parity/after/stopped.png) · [Held seek](../../../target/saved-readiness-parity/after/held.png)

## Matched cache pressure

The diagnostic Android 15 builds used the same chapter, local Leokani, 320 × 640 dp at 175% text, and 256 KiB each for memory and the temporary spool. The saved-audio budget was unchanged. Both readings began at sentence 13 of 24 and 50%.

| Condition | Ready from here | Saved or historical audio shown | TTS coverage |
| --- | ---: | --- | --- |
| Previous build with all records present | 3 | 21 prepared earlier | 3/24 |
| Updated build with all records present | 3 | 21 saved | 24/24 |
| Updated build after moving the saved records aside | 3 | 21 prepared earlier | 3/24 |

The updated fixture saved 24 records totaling 2,509,180 bytes. A held seek to sentence one kept the 50% playhead and the full ready count visible. Cancelling the seek left playback stopped. Moving the saved files out of the test app's cache revoked the saved count while preserving preparation history. Returning the files and restarting preserved their checksums, sizes, and modification times. Tapping the backward seek loaded the saved word intervals and reached AudioTrack. [Previous diagnostics](../../../target/android-resumed-disk-parity/after.log) · [Updated diagnostics](../../../target/saved-readiness-parity/pressure.log) · [After removing records](../../../target/saved-readiness-parity/after/pruned.png) · [Backward playback](../../../target/saved-readiness-parity/after/earlier-playing.png) · [AudioTrack events](../../../target/saved-readiness-parity/after/seek.log)

The timeline and preparation host suite passed 108 tests. The ARM64 no-default-features check passed. The standard package reused the workspace Cargo target and verified APK v2 and v3 signatures, 16 KiB ZIP alignment, and its staged assets. The APK SHA-256 is `833c9a312706fd7a29c4862c938b600cff47e1fe11f2dbb66dd8b37af20981ec`. [Host tests](../../../target/saved-readiness-parity/timeline-tests.log) · [ARM64 check](../../../target/saved-readiness-parity/no-default-check.log) · [Package checks](../../../target/saved-readiness-parity/android-package.log) · [Signed APK](../../../target/saved-readiness-parity/app-debug.apk)

The standard APK scored **9/10 on the Android 15 visual rubric**. It passed 20 portrait checks, eight landscape checks, and three shared-EPUB checks. The first landscape run finished all eight tests and captured an empty crash log before its cleanup was interrupted. The isolated rerun exited successfully. The 320 × 640 dp layout at 175% text left 374 dp of prose with Details closed and 218 dp with it open. At 375 dp, the paused backlog left 147 dp for prose. The shared EPUB returned to the original’s 15% position. The heading, transport spacing, and status labels still differ. [Portrait checks](../../../target/saved-readiness-parity/android-portrait.log) · [Landscape rerun](../../../target/saved-readiness-parity/landscape-verification/test.log) · [Shared EPUB checks](../../../target/saved-readiness-parity/android-shared.log)

The same standard APK passed four Continue reading audio checks. Comparing output to isolated Leokani sentences with their usual punctuation pauses found zero added frames at the four measured joins. Eight Linux tests covering the shared saved-audio store passed. The saved-audio UI verification covers stopped Android preparation. Equivalent live playback, Linux, and browser readouts remain open. ADB listed zero physical devices. [Continue reading tests](../../../target/saved-readiness-parity/android-digital.log) · [PCM comparison](../../../target/saved-readiness-parity/android-digital-analysis.log) · [Linux disk tests](../../../target/saved-readiness-parity/linux-disk-tests.log)
