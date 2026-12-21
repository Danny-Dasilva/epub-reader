# Desktop app volume

The GPUI desktop reader has an app-volume slider and mute button. Volume is applied in the native audio callback with a five-millisecond gain ramp; it does not change the content frame clock. The level and last audible level are saved separately from the system mixer. The slider supports mouse click and drag and exposes a numeric accessibility range.

The offline desktop suite passed 59 tests with five model/device tests ignored. Its volume checks cover stereo sample scaling, a bounded gain ramp, mute, restoring the previous audible level, and preference persistence. A separate Phonon test completed through an ALSA null output; that device discards audio.

On a disposable Linux Xvfb display, the [restart test](restart-test.py) set 40%, restarted the app with the same temporary library, and produced [this screen](after-restart.png). A separate interaction checked 40% → mute → 40% and inspected the saved values. The temporary libraries and displays were removed.

This is not a listening test, a physical audio-device test, an accessibility-client test, or a Windows/macOS validation. A follow-up [normal-close test](../desktop-volume-close/README.md) covers a change made during the 200 ms save debounce; forced termination remains untested. Desktop playback speed and other web-reader features remain incomplete.
