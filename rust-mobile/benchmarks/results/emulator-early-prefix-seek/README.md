# Experimental cached prefix and seek

A private silent Android 35 x86_64 emulator with ARM translation used a three-sentence Sky fixture and the opt-in diagnostic build. Two sentences were cached while synthesis of the third was in flight. Playback started from the cached prefix, then a 15-second backward seek restarted it. The [trace](events.log) shows the replacement job queueing both cached sentences and beginning their output at adjacent frame offsets. The old synthesis subsequently ended incomplete, and the replacement job prepared the third sentence. The sampled crash buffer was empty.

This checks one interruption ordering; the logged frame offsets do not measure the sound actually emitted or establish physical-device behavior. The standard APK was restored and verified, and the experimental path remains off by default.
