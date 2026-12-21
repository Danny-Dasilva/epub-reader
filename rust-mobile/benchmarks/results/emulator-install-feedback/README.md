# Installer feedback in settings

A disposable Android 35 x86-64 emulator with ARM translation and audio
disabled ran the default-feature build at 1080 × 1920 / 420 dpi. APK SHA-256:
`210aa8cc1f51a32bd1ba1dbdcd36e445cee784e71b1e0ac51efb7619a79a0d38`.

After tapping Install Sky, [settings showed the in-progress message](during.png)
and a Cancel control. [Completion](after.png) showed that Sky was ready and
that word highlighting requires the timing model. The lower action was partly
obscured at the original scroll position; a [subsequent scroll](scrolled.png)
made Download word timing fully visible. Both Sky ONNX files were present in
app-private storage. The event buffer contained no crash or ANR entries.

This was one manual emulator run. It did not exercise cancellation, a
per-file percentage, the word-timing download, playback, TalkBack, smaller
viewports or physical-device behavior.
