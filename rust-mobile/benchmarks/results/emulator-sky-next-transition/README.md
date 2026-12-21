# Sky next-sentence transition and cancellation

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation,
silent output and a 320 × 640 viewport ran diagnostic APK SHA-256
`53c59c0383066d29e253512b7108aa13b9028964ecd4191cdbe1605d89a45cec`.
It used the synthetic [book](book.json), local Sky and eSpeak, and the unsigned
Android CTC model (SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`),
with precise timing enabled.

Play was pressed while the second sentence was being synthesized. The
[trace](events.log) shows both sentences hitting the aligned cache with three
word timings each; first audio submission occurred 22.827 seconds after Play.
The silent [recording](playback.mp4) shows highlighted words in both sentences
and the queue advancing. The final [screen](after.png) shows sentence 2 of 2,
100% progress and playback finished. The sampled crash buffer was empty.

After restarting with the synthetic library reset, Play was again pressed
while the second sentence was being synthesized. The reader displayed
[Finishing prepared speech and Cancel](cancel-pending.png), then
[Playback cancelled](cancelled.png) after Cancel was pressed. The
[trace](cancel-events.log) has no playback lock or first-output marker in the
six seconds observed after cancellation. The sampled crash buffer was empty.

These are silent visual and diagnostic observations, not evidence of audible
continuity, timing accuracy against the spoken waveform, cancellation under
all races, or physical-phone performance. Audio submission is not a measure of
when sound becomes audible. The emulator and its private ADB server were
stopped after the test.
