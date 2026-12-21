# Experimental partial Leokani word provenance

When whole-sentence and existing clause mapping fail, the browser frontend now
tries a bounded set of whitespace cuts. For each cut it independently
phonemizes both sides, retains a side only if its existing complete word-mapping
check succeeds, and requires the concatenated phonemes to equal the exact
whole-context phoneme string. Source cuts and returned ranges must respect
grapheme boundaries, and all source/phoneme ranges are validated again. The
result is always marked **partial** and the reader warns that some words may
not be highlighted. This establishes an exact reconstruction of the model's
input, not audible word boundaries or equivalence to the native mapper for
the newly recovered words. Unknown model tokens and invalid timing remain
subject to the worker's existing fail-closed checks.

The search considers at most 32 cuts in input no longer than 512 UTF-16 code
units. If either limit is exceeded, it returns no new partial mapping. It runs
only with experimental word highlighting enabled; it does not alter the
phonemes sent to the model. The native mapper is unchanged.

Chromium with the pinned full-data eSpeak WASM preserved the existing 26 native
mappings in the 60-item synthetic holdout and returned additional partial
mappings for 32 previously unmapped inputs. On 25 additional mixed-script,
numeric and punctuation controls it preserved all 15 native mappings and
returned eight additional partial mappings. Phoneme strings matched native
in all 85 cases. These are hand-selected synthetic inputs: the new mappings
have no independent acoustic labels, and the counts are not a real-book
coverage estimate. Tests cover whole-output mismatch, repeated phonemes,
invalid ranges, and a whitespace cut inside a combining grapheme.

Six alternating, warmed Node.js runs of all 60 examples on an uncontrolled
Linux x86-64 Threadripper 7970X host took 8.2–10.3 ms for the [previous
frontend](frontend-before.mjs) and 25.2–32.9 ms with recovery. This is
frontend time for the entire synthetic set, not model inference or a phone
benchmark. The [raw output](measurements.json) and [measurement script](measure.mjs)
are retained. The comparison uses the pinned local WASM and holdout inputs in
`rust-mobile/target-espeak-web-sdk`; those files are generated local artifacts.

The source frontend SHA-256 at this measurement was
`351a3db4d895efdc50918758dfa3ea2dcdb5575add234a4419846012e9b99df6`;
the full-data eSpeak WASM SHA-256 was
`2dc22d580b377ffe5718836b8e5cbac8f8827ac7dd473b6f87e0ddd35562dcc6`.
The staged web frontend and its checksum were updated, and the service-worker
cache advanced to v45. Real-model Chromium playback/highlight, offline,
control and timing regressions passed; none establish speaker latency,
perceptual smoothness, or acoustic accuracy.

Reproduce from the repository root with:

```sh
node --test rust-mobile/prototypes/leokani-web-probe/espeak/test-provenance.mjs
node rust-mobile/benchmarks/results/leokani-web-partial-cut-2026-11-09/measure.mjs
```

For the Chromium corpus comparisons, use `compare-frontend.mjs` and the
full-data WASM, holdout and control inputs documented in the earlier
[mapping report](../leokani-web-mapping-2026-11-09/README.md). That script
checks native ranges where native returned them; extra partial ranges are
identified separately and must not be described as native parity.
