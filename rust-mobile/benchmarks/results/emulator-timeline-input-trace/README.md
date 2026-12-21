# Native Android touch and timeline geometry trace

A disposable diagnostic build (`79b89cccdfc26788a18e9ed0030fecd000d09476471abb97e52065853521b718`) ran the same [synthetic drag](../emulator-timeline-drag-audit/README.md) in the silent Android 15 emulator. The opt-in `diagnostic-timeline-touch` feature logs coordinates and is not part of the normal APK.

The first injected move requested x=230, but the native Android input callback reported x=289.1875; the timeline received the same value and its x=20–300 bounds converted it to sentence 24. A later injected x=230 arrived at the native callback and timeline as x=230 and mapped to sentence 19. The [trace](touch.log) also records the final release at x=230 mapping to sentence 19; the script did not independently verify the final playback selection. The crash buffer was empty.

This locates the observed preview overshoot upstream of GPUI's touch coordinate conversion and the timeline calculation for this synthetic emulator run. It does not establish whether Android's input dispatch, resampling or the injection mechanism caused it, whether a finger gesture behaves the same, or whether release can ever be affected. No gesture behavior has been changed on the basis of this result. The normal APK was restored with SHA-256 `c653f72dacbdf12e078614f0de6658c4312dfc0556ec88feb6e492efd8697939`.

The [script](run.py) expects its diagnostic APK at `/tmp/narrator-touch-audit/diagnostic.apk`, along with the local SDK and staged synthetic fixture and models. It creates and removes its own AVD and private ADB server. Diagnostic touch logs include screen coordinates; use only with disposable test data.
