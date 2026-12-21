# Leokani browser source mapping

The experimental WebAssembly eSpeak frontend now constructs grapheme-aware
source candidates, checks standalone pronunciations against the complete
phoneme output, handles validated numeric/title/compound spans, and retains
independently matched clauses only after reconstructing the full output.
`provenanceComplete` distinguishes complete mappings from partial ones. A
missing mapping does not mean speech is absent. A final validator rejects
invalid or overlapping ranges, ranges splitting graphemes or UTF-8 code
points, and unordered phoneme ranges. Numeric expansions can share exactly one
source span. This validation does not inspect model durations or establish
where words are spoken.

On the existing synthetic holdout, Chromium matched native phoneme strings for
60 of 60 inputs and returned mappings on 26 (previously 13). Each returned
mapping and its completeness flag exactly matched native. Ten previous controls
had six mapped (previously five). The additional [25 controls](controls.json)
cover mixed scripts, accents, emoji, numbers and punctuation; all phoneme
strings matched native and 15 mappings matched. The local [native results](native-controls.json)
are retained. These are small hand-selected fixtures, not a real-book
coverage study, and native agreement is not acoustic validation.

**The reduced English-only eSpeak bundle is unsafe for unrestricted text.**
On `A العربية text appears.` it silently omitted the Arabic segment, while
the full-data WASM matched the full native eSpeak output. Use the full-data
bundle for these comparisons; even that result does not prove pronunciation or
all language coverage. The browser voice must reject unmapped model phonemes
and validate duration lengths, finite/ordered intervals, source bounds, and the
output playback clock before displaying word timings.

Tests:

```sh
node --test rust-mobile/prototypes/leokani-web-probe/espeak/test-provenance.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/prototypes/leokani-web-probe/espeak/compare-frontend.mjs \
  rust-mobile/target-espeak-web-sdk/espeak-probe.mjs \
  rust-mobile/target-espeak-web-sdk/espeak-probe.wasm \
  rust-mobile/benchmarks/results/leokani-web-mapping-2026-11-09/controls.json \
  rust-mobile/benchmarks/results/leokani-web-mapping-2026-11-09/native-controls.json
```

The first test includes non-finite, out-of-range, out-of-order,
grapheme-splitting and UTF-8-splitting cases. The second requires the locally
built full-data eSpeak WASM and pinned browser described in the
[build report](../leokani-espeak-wasm-2026-11-09/README.md). The recorded
frontend SHA-256 was `41acbd0563ea1716c9da91bc5607e6e22dd9c2076b4023f5cc6d38d3c96be795`;
the full-data WASM SHA-256 was
`2dc22d580b377ffe5718836b8e5cbac8f8827ac7dd473b6f87e0ddd35562dcc6`.
