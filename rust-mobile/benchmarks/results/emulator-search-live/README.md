# Live search smoke test

On 2026-11-11, an isolated Android 15 x86-64 emulator with ARM translation,
audio disabled, and a 720×1604 / 280 dpi override ran experimental Sky APK
SHA-256 `ce4f49f373e53f496e84066dd3dd20e9362dd79a98711fde658773f0bf15e8e6`.
A synthetic EPUB was imported using the file picker; no voice model was staged.

Typing `light` without pressing Find produced one result with a chapter title,
excerpt and purple match while the keyboard was open ([result](search-results.png)).
Tapping the result closed search and moved the timeline from sentence 1 to
sentence 4 ([selected](result-selected.png)). The test checks one query and
one result only; it does not test rapid editing, long lists, landscape, themes,
screen readers, playback, audio, or the physical Moto. The emulator, private
ADB server and temporary shared-memory files were removed after the test.
