# Preparation pulse

On 2026-11-11, the default Android app built and packaged using the existing Cargo target and offline Gradle cache. APK SHA-256 `11f7fabaee9a7e64f2a301d0d8f6fdde85153378f2a8670b05185bf3e95d0d61`. ZIP integrity and APK signature checks passed. Three host theme tests cover pulse endpoints, symmetry, malformed phase input and text contrast across the cycle. The Moto was awake in another foreground app, so this APK was not installed or exercised on it.

The row containing a visible preparing sentence can run a 1.8-second synced pulse with a 15 fps cap. It shares the existing word-animation wrapper, retaining the word transition's independent deadline. When Android animations are disabled, the preparation color remains static. The stopped preloader samples the Android setting on its existing background polling path. The selected sentence while stopped can show its preparing or retained state, which the position-prioritized timeline otherwise masks.

The pulse is a cosine approximation of the web easing and has not been visually or performance tested on a device. Validate stopped and active preparation, reduced-motion changes, row recycling and scrolling, overlapping word animations, cancellation, seeks, backgrounding and frame pacing. Experimental feature combinations were not built. Full app parity and acoustic timing validation remain outstanding.
