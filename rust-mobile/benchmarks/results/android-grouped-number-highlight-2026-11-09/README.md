# Grouped-number highlight: disposable Android emulator

On a new API 35 x86-64 emulator with ARM64 translation, host software graphics,
and audio disabled, the normal debug APK SHA-256
`c70442ff2ca50507c4ebf9b233fad234d8f09d0e4cd7d86b67b9032b38986b0f`
opened a synthetic [EPUB](fixture.epub), SHA-256
`4df17e9cd850ff88b6c980b9f048077103ce75e8037f6e33dce59493313356a3`.
The installed APK hash matched and the bundled asset verifier passed. A 1.5 GiB
quota reservation succeeded after emulator boot. The app was explicitly set to
Leokani; its aligned model and eSpeak data were staged from local pinned assets.

The selected saved position was chapter `ch1`, sentence index 2, text
`The count is 1,000.`. A first capture started too late and only saw playback
finished. For one bounded retry, Previous reselected that sentence and a script
started playback and captured 45 screenshots at roughly 80 ms intervals plus
ADB/capture overhead. A sampled [frame](highlight.png) shows the full `1,000`
range highlighted and status `Playing.` The screenshot verifies one visual
sample, not every token, word-boundary timing, voice pronunciation, sound
quality, smoothness or physical-device behavior.

All staged Leokani/eSpeak model-file hashes matched the [host manifest](model-manifest.sha256)
immediately before and after playback; the synthetic EPUB hash matched after
playback. The app was force-stopped and the unique emulator, its dedicated ADB
server and virtual display were stopped. Only the new `/tmp/narrator-grouped45/avd`
directory was removed. Previous emulator data, backups and physical devices were
not accessed. See [host provenance tests](../leokani-grouped-provenance-2026-11-09/)
for the exact eSpeak and real-model checks; their model-derived sample intervals
are not independent acoustic labels.
