# Leokani duration and CTC cross-check

Five short English prose sentences were synthesized with the current Leokani
7M INT8 model and contextual G2P on Linux x86-64. For each sentence, the same
generated waveform was aligned by the separate Wav2Vec2 CTC model. The exact
UTF-8 source ranges and words had to match before comparing the estimates.
The WAVs and [per-word results](report.json) are retained here for listening
and future human annotation. All five used the contextual frontend, not the
eSpeak fallback; all 37 source words received structural model mappings.

The Leokani model-duration estimates started a median 30 ms later than CTC
(maximum absolute start difference 60 ms). Their end estimates differed by
more than 100 ms for 9 of 37 words. The final word in each sentence ended
320–500 ms later in the model-duration estimate than in CTC (median 385 ms);
for the other 32 words the mean absolute end difference was 60.6 ms, with a
maximum of 185 ms. These numbers describe **disagreement**, not accuracy.
Forced CTC can place words even when the spoken audio differs, and the
model durations themselves are not human boundaries. No automatic offset,
silence trimming, or highlighting change is justified by this small sample.
Human labels and listening across varied punctuation, names, speeds, voices,
and real books are still required.

Each numbered WAV has a matching `.words.txt` transcript for blind annotation
using `benchmarks/word-annotation/`; do not inspect the prediction JSON before
marking. Once a human reference is complete, its matching `.capture.json` can
be passed to `benchmarks/leokani-capture-predictions.py` and then to the existing
merge/evaluation scripts. The current capture manifests were reconstructed
from `report.json` after measurement; they contain the same audio identity and
model word intervals, not additional labels. Five manifests passed the
converter against synthetic metadata only. No human annotations are included.

One subsequent execution of the capture script reproduced the WAV SHA-256
and every recorded interval for all five inputs on the same host and runtime;
this does not establish variability across devices or runtime configurations.
The CTC model receives the retained 24 kHz mono PCM16 WAV, so it observes
clamped and quantized samples; the Leokani intervals refer to the original
float PCM on the same sample timeline. The small convenience corpus was not
randomly sampled and host execution does not measure Android latency or audio
device presentation. Each run was generated once; variability and source
selection bias were not measured. Binary/model/audio hashes and the raw word
intervals are in the JSON.

Reproduce to a **new** output directory from the repository root, using local
models and a compatible ONNX Runtime library:

```sh
cargo +1.97.1 build --locked --offline --release --manifest-path rust-mobile/Cargo.toml \
  -p reader-tts --bin context-speak -p reader-align --bin align-benchmark
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
python3 rust-mobile/benchmarks/leokani-ctc-crosscheck.py \
  --speaker rust-mobile/target/release/context-speak \
  --aligner rust-mobile/target/release/align-benchmark \
  --model rust-mobile/models/leokani-tts-7m/leokani-aligned.onnx \
  --config rust-mobile/models/leokani-tts-7m/config.json \
  --g2p rust-mobile/models/leokani-g2p --espeak /absolute/path/to/libespeak-ng.so \
  --ctc rust-mobile/models/wav2vec2-ctc/model_int8.onnx \
  --vocab rust-mobile/models/wav2vec2-ctc/vocab.json --output /tmp/new-crosscheck
```

The run used ONNX Runtime 1.31.1, SHA-256
`fc44112fbe06d7d689c57e11d3862031f64711007e4ee020f8eed5185fd2c1d3`,
and Debian eSpeak NG library/data `1.52.0+dfsg-5build1`. Source hashes at
capture were `leokani.rs` `1ed6a8e967c91b756ec05c644892f7ac9fa4dd67c670be8b3ea370cdc930b132`,
`g2p_context.rs` `a26b6908e8d7ec22254424b401178149de4d3825b43a22f60edd8e9a6a4cbf54`,
`espeak.rs` `c0c252ade1883dd57d81b46083d208e68419079a9ae3c9236535a51cb26e1916`,
and aligner `lib.rs` `f5e7271df0e74f405b87a25fb666f04883ac53e6c61dc659c396f52a6d22063b`.
The worktree was shared, not frozen, so these hashes do not prove a fully
hermetic build.
