# Long-sentence playback handoff experiment

On a silent Android 15 x86-64 emulator using ARM translation, two diagnostic builds played the same synthetic 100-word sentence. The runner requested Play immediately after the first sentence's background synthesis began. The existing policy waited for the whole prepared sentence; the comparison disabled the Leokani handoff, canceled preparation and streamed foreground synthesis. The independent local eSpeak/WASM frontend produced 600 model tokens for this fixture; this count is not an Android instrumentation measurement.

| Diagnostic policy | Play to first output submission | Output observation |
| --- | ---: | --- |
| Wait for preparation | 24.785 s | Cache hit; 734,400 frames submitted in the first output buffer. [Trace](handoff/events.log) |
| Cancel and stream | 15.849 s | Cache miss; 470,400 frames submitted in the first output buffer. [Trace](control/events.log) |

Each result is a single, unpaired run; the crash buffers were empty. Output submission is not time to audible sound, and the emulator has no audio output. These numbers do not establish physical-device performance, transition quality, or word-timing accuracy. The comparison requested Play at the start of inference and does not show what happens when preparation is nearly complete. An earlier [shorter-sentence experiment](../emulator-leokani-handoff/README.md) favored waiting, so this result alone does not justify disabling the handoff generally. No production playback policy changed.

The [runner](run.py) creates a disposable AVD and fixture and uses a private ADB server. Diagnostic APK SHA-256 values: handoff `8319679dadbdafb8eb3bf7d74f2fe6e7fb4ee04995a97a549cb8b37cb91490a8`; control `eb2eb25b54290c819da9afb96613cb26288ff3f2ac047c2ed9bd8d7c69e749cd`. They are separate from the normal APK. Before changing policy, compare repeated early and late requests across sentence lengths and phone hardware, verify cancellation and navigation races, and evaluate audible continuity and timing against independent annotations.
