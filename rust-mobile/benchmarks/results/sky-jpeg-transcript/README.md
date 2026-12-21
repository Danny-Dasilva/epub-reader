# Sky JPEG transcript

The Sky frontend can pronounce `JPEG` as “jay peg.” The mapper now accepts
those two transcript words only if their complete isolated pronunciation
matches the original abbreviation, and the existing full-sentence check also
passes. Both words retain the same displayed source range. Unknown readings
remain unsupported, and synthesis is unchanged.

The bundled host eSpeak frontend reported `dʒˈeɪpˈɛɡ` for `JPEG` and
`dʒˈeɪ pˈɛɡ` for `jay peg`. With local Sky and CTC models, the host probe
returned the [merged source intervals](alignment.txt) for `The JPEG arrived.`
The focused transcript tests include rejection of a mismatched expansion and
whole sentence. These model-derived intervals are not independent acoustic
labels and do not establish perceived highlight accuracy or audio quality.

Run the frontend probe with `cargo run --offline --release -p reader-tts
--example sky_acronym_probe -- ESPEAK_LIBRARY ESPEAK_DATA_PARENT`. The Sky/CTC
probe is built from `benchmarks/sky-v3-rust/Cargo.toml`; see the adjacent
`sky-hour-linking-r` report for its required assets and invocation.
