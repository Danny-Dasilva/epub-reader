# Moto Leokani generation-rate structural check

On 2026-11-11 a standalone ARM64 executable built from
`crates/reader-tts/src/bin/leokani-speed-check.rs` ran under the installed debug
app's UID on a locked Moto G 5G 2025. It used the app's installed Leokani model,
config and ONNX Runtime and a fixed “Hello world.” phoneme fixture with manually
specified source-to-phoneme ranges. It did not play audio or read a user book.

| Generation speed | PCM samples | First word sample range | Second word sample range |
| --- | ---: | --- | --- |
| 0.90× | 42,600 | 10,200–19,800 | 21,600–37,800 |
| 1.00× | 38,400 | 9,000–17,400 | 19,200–34,200 |
| 1.10× | 37,200 | 8,400–16,800 | 18,600–33,000 |
| 1.25× | 31,200 | 7,200–14,400 | 15,600–27,600 |
| 1.50× | 25,800 | 6,000–11,400 | 12,600–22,800 |

Each run returned finite PCM and two nonempty, ordered intervals within the
PCM length. These are structural checks for one fixture; no human or acoustic
reference establishes whether the word boundaries are accurate. This did not
test G2P provenance, sentence transitions, AudioTrack, highlighting, the app
process or settings persistence.

The test executable SHA-256 was
`4ba3d1f12c9d3762e04a8981d6d4babf141dec0cb786ebd031f4895b40d73d40`.
It linked the UI133 Android `reader_tts` rlib with SHA-256
`275c6f432dc66f55f4616f566b827eb22892695d1e923f9683ef0f6740b8f441`.
Installed model, config and runtime SHA-256 values were respectively
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`,
`9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`, and
`e40f09d07dc53726b8bfbf48a7907673b8f86718a057655a62790a39874a7302`.
The uniquely named app-cache test executable was removed afterward.

## Preferred G2P and fallback fixtures

Two further standalone ARM64 checks used the same installed eSpeak library,
voice data, Leokani model and Rust speech-library snapshot. The first exercised
eSpeak as the frontend; the second loaded the installed contextual G2P assets
and followed the reader's contextual-first, eSpeak-fallback selection. They ran
under the app UID without playing audio or reading a user book.

| Fixed phrase | eSpeak-only result | Contextual-first result |
| --- | --- | --- |
| Hello world. | Complete provenance; 2 words mapped | Contextual path; 2 words mapped |
| The lantern glows. | Complete provenance; 3 words mapped | Contextual path; 3 words mapped |
| A quiet room. | Incomplete provenance; no mappings | Contextual path; 3 words mapped |

The contextual-first run produced finite PCM and nonempty, ordered, in-range
source/sample intervals for all mapped words; the three fixtures had no
unsupported model phonemes or omitted source ranges on that path. The eSpeak
fallback intentionally suppresses word mapping for the third phrase rather
than guessing. This is a known fallback coverage gap, not proof that the
preferred path is acoustically accurate or that every phrase will map.

The eSpeak-only and contextual-first executables had SHA-256 values
`6e052dd751cb018f96eebe2a6e0f5e98526e68faabbc4fb7f8c24b4475f43a2d` and
`4efc74e7efcf305551ad06db3f2f433e6327c704ca81a100335f403113be3a41`.
The five installed G2P assets had SHA-256 values, in `context.onnx`,
`leokani-g2p.data`, `leokani-g2p-words.data`, `oov-encoder.onnx`,
`oov-decoder.onnx` order:
`b525b8e290004d33f5996c4954bcf289654806133b32289b7842c49da5ac1d20`,
`b25d3baf82efc5da668b47bf34a86e7900378b2236d56bcf75cfd4a167d61a1b`,
`fa88a96b7e42c61b8e7b9acaf9787e8537d3d1e8dd4e06764e05e75537fc2aa2`,
`4a91d053c5cba5b910bc8aa4c1301e2db4dd33f47b9e3841df9e4596ef7ef3a`, and
`fe951d01dc9f2b8e1e3a6bba224ba74ea256713029c8512a02c4192ca503619e`.
The uniquely named test executables were removed after the checks.

An expanded contextual-first run on the same Moto and installed assets tested
11 fixed phrases: “Hello world.”, “The lantern glows.”, “A quiet room.”,
“The ship sailed at dawn.”, “She can't go.”, “The date is 2025.”,
“At 12:45, she left.”, “Dr. Miller waited.”, “She paid $12.50.”,
“Café lights glow.”, and “I read it yesterday.” Each produced finite PCM,
no unsupported phonemes, complete provenance, and structurally valid mappings
for all source words. The contraction, date, time, abbreviation and accented
phrase used the eSpeak fallback; the others used contextual G2P. This is a
small structural corpus, not a measurement of acoustic alignment or app UI.
The expanded executable SHA-256 was
`2936228dc01e61bbd21081a28f9ad37480b28e79c9bb87bda2e2a637d0cdb1c9`;
its uniquely named app-cache copy was removed afterward.
