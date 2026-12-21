# Timeline queue summary during inventory checks

The normal Android build now shows “checking audio” in the pinned timeline summary while its saved-audio inventory is unresolved, rather than showing a zero queue count. Its detailed loading line also avoids reporting a queue count during that interval. A host test checks unknown inventory, a confirmed empty queue, a nonempty queue, active stopped preparation, and the idle summary; 26 timeline and queue tests passed together.

A fresh, silent Android 35 x86_64 emulator with ARM translation opened the synthetic Sky book and requested Play during cold startup. The [startup screenshot](starting.png) shows the normal queue display after the check had already resolved; it does not capture or validate the new transient label. The sampled crash buffer was empty. An earlier [seek attempt](../emulator-queue-checking/seek.png) selected the sentence being prepared and showed the existing handoff status, so it also does not validate the checking state.

The normal APK passed staged-asset, ZIP and signature checks and was installed without clearing data on the connected, dozing Moto. Its installed SHA-256 matched `89784be303501f506caff6eef35b9e2d2b0637813b30ac2c75d5479b5e02ee25`. It was not launched on the phone; visual checking-state and accessibility validation remain outstanding.

A later diagnostic recording captured the transient state in [this frame](../emulator-sky-the-variants/checking.png). That is still a silent emulator observation, not physical-device or accessibility validation.
