# Android contextual article highlight

A private silent Android 35 x86_64 emulator running the ARM diagnostic APK used local Sky/eSpeak and CTC assets with the synthetic [book](book.json). Its first sentences were `The FBI arrived.` and `The BBC spoke.` The [trace](events.log) shows both sentences synthesized, aligned and retrieved from the sentence cache with three display-word intervals each. The [recording](playback.mp4) shows the green mark on [The](the.png) followed by [FBI](fbi.png). Its [checking-audio frame](checking.png) also captures the timeline state that an earlier cold-start attempt missed. The sampled crash buffer was empty. The third sentence's unsupported fallback was not observed; this recording has no audio and does not establish acoustic synchronization or frame smoothness.

The normal Android APK passed asset, ZIP and signature checks. It was installed on the dozing Moto without clearing data, and the installed SHA-256 matched `82c3c7dac4e602c0985ba45f5e5326e5d3b0d25e2d293697abde1f8aadd1934f`. The app was not launched on the phone.

The trace also records about 22.2 seconds from the Play request to first output while the next sentence's preparation finished. This translated-emulator result is not a Moto latency measurement, but it leaves the previously identified startup contention unresolved in the normal build.
