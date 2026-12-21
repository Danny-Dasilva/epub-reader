# Android manual pause and warning visibility

The Android Play/Pause button previously replaced any current status with
`Paused.` or `Playing.` immediately after a successful service request. This
could temporarily hide a sentence-specific speech or word-highlighting
warning until the watcher obtained a fresh accepted output-clock sample. The
manual action now changes only ordinary transport labels; warnings and
unrelated error statuses remain visible. When a later sentence has no warning,
the existing warning watcher still restores the appropriate transport label.

Nine standalone Rust status tests passed, including manual pause/resume with
speech-only, highlighting-only and combined warnings, preservation of an
unrelated error, and subsequent warning clearance:

```sh
rustc +1.97.1 --edition 2021 --test rust-mobile/apps/android/src/playback_status.rs -o /tmp/narrator-status-test
/tmp/narrator-status-test
```

A disposable API 35 x86-64 Android emulator with ARM64 translation, host
graphics and audio disabled ran the normal-feature debug APK. A synthetic
parsed [book](fixture.json) contained one long mixed Arabic/English sentence;
Leokani was selected in the disposable app's private preference. The bounded
[capture script](capture.py) observed the combined warning, then tapped Pause
and Resume. The warning remained visible in sampled [paused](paused.png) and
[resumed](resumed.png) frames, and the control displayed Resume and Pause
respectively. The test does not establish that no transient frame occurred
between samples; the deterministic status tests cover the assignment decision.
An earlier manual attempt missed the playback window and is not evidence of
pause behavior. Emulator audio output was disabled and no audible audio was
heard, so this does not validate
pronunciation, word timing, sound quality, smoothness or physical-device
behavior.

The debug APK SHA-256 was
`0f8721036f1823d43d5c6b96524bd477c4b485b1637e03e5ec4509d29e8cd51a`;
the installed APK matched before and after. The packaged native library and
fresh stripped library both hashed to
`882184913545cf0232f2c2228bb7a9b851cfaf8ad6c0dee9c36cbc1c37c7a97c`,
and the Android asset verifier passed. The fixture SHA-256 was
`d5ddc03f903c4d31e783bb839f9bb244a4e89e67d4d308bd6eae536f758d319e`
on host and guest before and after. Every staged eSpeak/Leokani model file
matched the [host manifest](models-host.sha256) on the guest
[before](models-before.sha256) and [after](models-after.sha256). Selected
[sources](source-before.sha256) and pre-existing [staged APK/JNI](staged-before.sha256)
were checked unchanged after the build. A real 1.5 GiB temporary reservation
succeeded before emulator boot and 1 GiB after boot.

The private emulator, Xvfb and dedicated ADB server were stopped; only this
test's AVD/configuration was removed. No physical device, pre-existing AVD or
user library was used.
