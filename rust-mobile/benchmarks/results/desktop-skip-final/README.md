# Desktop approximate skip controls

The desktop reader exposes −15 and +15 controls. Like the original reader, they move by four sentences within the current chapter and start playback from the chosen sentence. The mapping excludes a duplicate synthetic title consistently with the desktop chapter track. Button accessibility labels describe the approximate time.

The offline desktop suite passed 69 tests, with five model/device tests ignored. On an isolated Linux Xvfb display, [this scripted run](skip-test.py) opened a 120-sentence synthetic chapter, activated forward skip while stopped, then activated backward skip during voice loading. The chapter track moved from [sentence 1](before.png) to [sentence 5](forward.png) and back to [sentence 1](back.png). The app used an ALSA null output, and the temporary library and display were removed.

The control is an approximation based on four sentences, not an audio-timestamp seek. This test does not establish audible behavior, accessibility-client actions, other desktop platforms, or full feature parity.
