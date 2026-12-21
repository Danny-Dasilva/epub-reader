# Sky v3 graph smoke check

`check-sky-v3-graphs.py` ran the local duration and decoder ONNX files through
ONNX Runtime 1.31.1 CPU on the host with two intra-op threads. A fixed
pre-phonemized `həloʊ` fixture encoded to 11 tokens including blanks. The
duration graph returned 41 frames and the decoder returned 10,496 finite
samples at 24 kHz using zero noise. One run measured 2.54 ms for duration and
57.74 ms for decoding after model loading; these timings are host observations,
not an Android performance claim. Raw little-endian float output SHA-256 was
`07e8a33c61a442cb8e06df553517ff87a5ff679e237c7cbbf6577a53ec9be4e1`.

Input SHA-256 values:

- `config.json`: `9a1a4c62016ba36d7952e1472da9c772055119d479ab1d25c6570271bf232eb3`
- `symbols.json`: `69d6d41a0b4e0392f897d3a186f3059f498c0ac16b9b411ec6fd428fc16e0de3`
- `onnx/duration.onnx`: `24a79171f37c63123de067b87eb223dcc0d79dfa9ece5a05f4fe43a2de023af7`
- `onnx/decode.onnx`: `f812a3cc4af764a5c84dcc5660673bdbb5a0a8365e523466af67b2113c8c5526`

This verifies one graph input/output contract only. The fixture bypasses the
web phonemizer and uses zero noise, and the script does not apply the web fades
or boundary pauses. It is not a Rust implementation, comparison against web
PCM, listening test, alignment check, or measurement on the Moto.
