# Retained colons in Phonon transcript mapping

The pinned `ptts` 0.6.0 English normalizer and checkpoint tokenizer preserve
colons with no adjacent spaces in examples such as `alpha:beta` and `a;b:c`.
The current transcript mapper interprets those colons as separators and returns
word ranges for the neighboring lexical spans. By contrast, `Note: hello` and
`a : b` normalize their colon to a comma, and numeric `10:30` is already rejected
because the normalizer retains digits. These observations show a mapping
assumption, not that a retained colon is spoken or that any highlight is wrong.
Unlike its retained-symbol comments for `&`, `#`, and `%`, the local frontend
source does not explicitly state that a colon is read aloud.

An exploratory host run synthesized four independent phrases with the pinned
Phonon model. `The label is alpha:beta.` produced 53,760 frames, versus 48,000
for `The label is alpha beta.`; `The key is foo:bar.` produced 48,000 versus
44,160 for `The key is foo bar.` at 24 kHz. These differing durations may
reflect punctuation or other generated variability; they do not identify what
was spoken. The existing acoustic model's greedy decoder returned merged or
misspelled outputs in all four cases, so it could not determine whether a colon
was spoken. The [raw synthetic diagnostics](case-0.json), [case 1](case-1.json),
[case 2](case-2.json), and [case 3](case-3.json) are model-derived, not human
annotations. No acoustic timing, pronunciation, listening or phone result is
established.

No production mapping change was made: rejecting every retained colon would
reduce coverage without evidence that the existing lexical mapping is wrong,
while asserting a spoken colon would be a guess. Independent listening or
labeled audio is needed before making either change. The synthetic f32 captures
are under `/tmp/narrator-colon47-*.f32` and may not persist. This run used one
shared Linux x86-64 host; runtime scheduling and nondeterministic model behavior
were not controlled. See [hashes](hashes.txt) and the copied synthetic probe
sources. The greedy executable was built in an earlier workspace state; no
claim is made that it represents a fresh build of the current aligner.

For a comparable investigation, create a scratch Cargo project using `ptts`
0.6.0 and the local `reader-tts` crate, use [normalizer-probe.rs](normalizer-probe.rs)
and [capture.rs](capture.rs), and provision the Phonon checkpoint and ONNX
Runtime separately. Generate case metadata containing sample counts and lexical
word/source ranges before invoking the existing `phonon-long-greedy` benchmark.
