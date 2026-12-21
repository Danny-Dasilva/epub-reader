# Experimental cached-start cancellation

On an isolated Android 35 x86_64 emulator running the ARM app through translation, the diagnostic build was given the same three-sentence Sky fixture as the [early-start run](../emulator-early-cache-start/README.md). Play was pressed while the second sentence was being synthesized; after the first output marker, the test tapped Books and observed the app for 30 seconds.

The [trace](events.log) records first output and then an incomplete second synthesis, with no subsequent voice-acquisition or next-sentence lookup marker in the observed interval. The [screenshot](after.png) shows the library and the crash buffer was empty. This checks one cancellation ordering; it does not verify starting a replacement session, audible playback, or physical-device behavior.
