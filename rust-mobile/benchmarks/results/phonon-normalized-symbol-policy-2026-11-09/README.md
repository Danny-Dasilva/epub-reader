# Phonon retained-symbol mapping policy

The Phonon English normalizer and pinned tokenizer retain symbols including
`€`, `£`, `¥`, `©`, `<`, `|`, `\\`, `_`, and `~` in standalone test inputs;
the previous source mapper silently omitted those symbols. The tokenizer's
round-trip does not show how the speech model pronounces them. If it speaks a
symbol, however, omitting that speech from the alignment transcript can shift
neighboring highlights. The new policy accepts normalized ASCII letters,
standard ASCII prose punctuation, whitespace, and Unicode combining marks
(the last preserves prior behavior); it rejects other retained characters.
Speech still plays when a transcript is rejected, but the sentence has no word
highlight. This is conservative and can reduce highlight coverage even where a
symbol would be silent. Ordinary punctuation and combining marks are retained
as a compatibility policy, not proven acoustically silent or correct.

The 60-item existing synthetic [G2P holdout](../../fixtures/g2p-holdout.json)
includes ordinary prose, punctuation, numbers, money, titles and Unicode.
Exactly 40 sentences mapped both before and after, and their spoken words and
source byte ranges were identical. All ten ordinary and all ten punctuation
cases remained accepted. It is a small hand-selected synthetic corpus and does
not estimate real-world coverage. In sixteen additional hand-written
[controls](controls.json), seven retained-symbol cases changed from accepted
to rejected; four typography cases (including curly quotes, em dash, ellipsis,
and a decomposed combining accent) and three normalized symbol expansions
remained accepted; two cases were rejected both before and after. In
particular, the existing normalizer retains precomposed `é` and the mapper
already rejects it; the decomposed-accent control does not imply broad Unicode
support. Full outcomes and ranges are in [holdout.jsonl](holdout.jsonl) and
[controls.jsonl](controls.jsonl).

[Tokenizer sweep](tokenizer-before.txt) records normalizer output, tokenizer
round-trip and previous mapping for isolated characters; it used ptts 0.6.0
and tokenizer SHA-256 `691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936`.
Round-trip equality does not establish pronunciation, highlighting accuracy,
or safety of accepted punctuation. No actual model audio, listening, device
performance, or human timing labels were evaluated. The change was tested
with 16 native and 16 shared-web transcript unit tests. The web WASM package
was subsequently rebuilt from current source; its Chromium transcript test
passed nine cases including a retained euro sign. The offline shell and web
auto-scroll browser tests also passed with that package. The service-worker
cache was advanced to v41. A normal-feature Android debug APK was subsequently
[built and checked](../android-current-build-52-2026-11-09/README.md), but not
run on a device. The Linux desktop suite subsequently passed 35 tests (three
model/audio tests ignored), and an offline release build succeeded with SHA-256
`069bf72e7be65afe49cbbe406b08744a2a67bbc6e0bf3274e83a6453ea331360`.
That rebuild alone does not validate sound, timing, or other desktop platforms.

The before source snapshot SHA-256 is
`1784cc55ad455930377172dbedc16c0bae42ec00ccbc7ef09490e2da7a67ba47`;
after source SHA-256 is
`87e928baf118c3a573c3480140d6f9496b85e9c1fd6b2921291b1052c7ceca8b`.
To reproduce the native before/after comparison from the repository root:

```sh
CARGO_TARGET_DIR=rust-mobile/target cargo run --locked --offline \
  --manifest-path rust-mobile/benchmarks/results/phonon-normalized-symbol-policy-2026-11-09/Cargo.toml \
  -- rust-mobile/benchmarks/fixtures/g2p-holdout.json > /tmp/phonon-policy-holdout.jsonl
```

Use `controls.json` as the last argument to replay the controls. The probe
compiles the checked-in before source and current after source; source changes
after this report change the comparison. The recorded holdout output was
reproduced byte-for-byte with this command.
