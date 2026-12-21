# Active-sentence underline

On 2026-11-11, the default Android app was built with the existing benchmark-profile target and packaged using the offline Gradle cache. APK SHA-256: `71f99e69dd0abe97366be8e6f355f84b2c80e3dd2cd6e2deffd9ca5ed88a959a`. ZIP integrity and signature verification passed. Five host formatting-plan tests passed, including active-word and sentence-state overlap. The Moto was displaying a different app, so this APK was not installed or exercised on it.

During a playback session, the selected sentence receives a colored underline, including when word timings are absent. The reader preserves authored underline formatting where it overlaps because GPUI supports one underline per text run. This differs from the web's separate inset box-shadow, and has not been visually checked across line wraps, text directions, themes, seeks, pause, or playback startup, nor measured for frame impact. It must not be treated as validated visual parity.

The web marks a sentence played after a sentence-end event. The Android timeline's passed state is position-based and is not sufficient evidence that audio completed, especially after seeking. Played-sentence text dimming still requires tracking real completion. The prep pulse and ASR-specific word color are also outstanding.
