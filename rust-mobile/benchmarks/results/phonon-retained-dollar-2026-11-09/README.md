# Phonon retained dollar provenance check

The pinned `ptts` 0.6.0 English normalizer preserves `$` in inputs including `A $ B.`, `A$B.`, and `The price is $whatever today.`. A probe of the pinned Phonon tokenizer at `/tmp/epub-phonon-pinned/tokenizer.json` encoded and decoded these forms without dropping `$`. For `A $ B.` the token IDs are `[803, 1403, 997, 663]`, with ID 1403 corresponding to `▁$`; the vocabulary also has `$` at 3993. Before this change, the transcript mapper silently discarded the character and returned mappings for the adjacent words. A retained token is not proof that the model pronounces it, so its acoustic contribution cannot safely be assumed.

The mapper now declines word alignment whenever the normalized text retains `$`, as it already does for other unverified retained symbols. This trades coverage for avoiding potentially shifted highlights; it does not change speech synthesis or establish word timing accuracy. Decomposed Unicode and punctuation controls are included in the regression test.

The normalizer rewrites `It costs $5.` to `It costs 5 dollars.` and `$0.01` to `1 cents` in the tested context. Those inputs remain unsupported for mapping because the current mapper already declines retained digits. Already-spelled `It costs five dollars.` remains mapped. This change does not add numeric currency alignment.

Verification: the pinned frontend/tokenizer probe reproduced retained `$` and the post-change mapper rejected it; `cargo +1.97.1 test --offline --manifest-path rust-mobile/Cargo.toml -p reader-tts --lib transcript::tests` passed 15 tests. A broader initial test attempt exhausted `/tmp` quota and was replaced by the focused library test using a workspace target. No acoustic or physical-device measurement was performed.
