# Missing pronunciation files smoke test

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM
translation and a 720×1604 / 280 dpi display ran experimental Sky APK
`02e3650fe3749b39a049cdb82f454909bbc96cf795fb32f4130f5d1eb9d6a1df`.
A synthetic EPUB and a partial Leokani installation (voice graph, config and
eSpeak data, but no contextual pronunciation files) were staged manually.
The reader showed [two unprepared items and the reinstall hint](missing.png).

After the contextual files were copied into the emulator and the app was
restarted, the same book reached [four prepared and four retained](prepared.png)
with no hint. This tests one synthetic fixture and manually staged assets; it
does not test the network installer, corrupt files, other voices, accessibility,
physical-device behavior, acoustic quality or timing accuracy. The emulator,
temporary model copies and private ADB server were removed afterward.
