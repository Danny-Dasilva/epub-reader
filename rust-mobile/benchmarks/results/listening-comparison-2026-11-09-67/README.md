# Host sentence-transition listening clips

These four local recordings use the same synthetic four-sentence
[`sentence-transitions.txt`](../../fixtures/sentence-transitions.txt) passage.
They are material for a listening comparison, not a quality result. No listener
judgment or independent word-boundary annotation was collected.

| Voice | Separate requests | Grouped candidate |
| --- | --- | --- |
| Leokani | [separate](leokani-separate/complete.wav), 14.425 s | [primed](leokani-primed/complete.wav), 13.875 s |
| Phonon | [separate](phonon-separate/complete.wav), 13.120 s | [grouped](phonon-grouped/complete.wav), 12.320 s |

Leokani's separate recording is four requests; its primed recording groups the
middle two sentences, retaining the first and last separately. Both use the
local contextual G2P and aligned INT8 model. Phonon's separate recording is
four requests, while the grouped recording feeds all four sentences as one
request to the Q8 model. The two grouped strategies are distinct experimental
candidates and are not enabled by default in the Android reader. The complete
WAVs concatenate generated samples without adding silence, trimming,
crossfading, resampling, or gain normalization. All are mono 16-bit PCM at
24 kHz. Peak absolute sample values are 14,457 and 12,803 for Leokani's
separate and primed clips, and 14,502 and 14,203 for Phonon's separate and
grouped clips. Loudness differences can bias preference.

This is offline synthesis on Linux x86-64, not a recording from the Android
player. It excludes output buffering, gaps from slow inference, audio routes,
device timing, and word highlighting; Leokani's frontend may also fall back to
eSpeak in the app. The scripts use the shared Rust TTS implementation and
fixture, but do not reproduce the complete reader pipeline. Grouping can alter
pronunciation and prosody. These files cannot establish natural transitions,
acoustic timing accuracy, or a performance comparison. Sequential runs on a
shared host had no randomized order, thermal control, or repeated trials.

To compare one voice's two files, open the existing local
[`listening-test`](../../listening-test/) page and select the pair. Run from the
repository root:

```sh
python3 -m http.server 3420 --bind 127.0.0.1 --directory rust-mobile/benchmarks/listening-test
```

Open `http://127.0.0.1:3420/`, use the same output device and volume, and
select the two files for that voice. The page balances side assignment, but
repeated recordings can be recognizable; it is not a double-blind study.

The [input manifest](input-before.sha256) records SHA-256 hashes for the
fixture, both binary executables, model files, G2P files, selected source and
the host ONNX Runtime. All 51 listed hashes matched after generation. The
snapshot was taken after the binaries were built and is not a hermetic build
provenance record; not every compiler or dependency was hashed. The
[output manifest](outputs.sha256) records the WAVs, logs and generation script.
WAVs may be ignored by Git and require separate preservation.

For a fresh output directory, copy [generate.py](generate.py) into a new
directory at the same depth under `benchmarks/results`, provision the same
models, build `context-chunk-benchmark` and `phonon-ab` with the locked
offline manifest in `benchmarks/context-chunks`, then set `ORT_DYLIB_PATH`
and run the copied script. It refuses to overwrite its output subdirectories.
Different runtime, models, source or hardware can produce different audio.
