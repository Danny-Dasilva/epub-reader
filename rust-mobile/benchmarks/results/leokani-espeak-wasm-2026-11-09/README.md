# Experimental Leokani browser frontend

This is an isolated prototype, not a selectable reader voice. The exact pinned
eSpeak NG source revision `c644946a0f59c7d21a120d220aba475d6916e1f1` was built
with Emscripten 3.1.69 and the same locally built eSpeak data used by the
native reference. A small bridge supplies the native frontend's `en-us`, IPA,
tie, and clause options. A JavaScript prototype ports the native frontend's
clause splitting and IPA-to-Leokani transformations. It also performs a narrow
ASCII-only standalone-word reconciliation; other text has no provenance.
All mappings are experimental and are not connected to reader highlighting.

On headless Chromium 145 / Linux x86-64, raw eSpeak clauses for all 60 existing
synthetic [holdout phrases](../../fixtures/g2p-holdout.json) matched the pinned
native eSpeak library exactly. Result files [native](native-holdout.json) and
[WASM in Node](web-holdout.json) are retained; the Chromium test also compared
the full native results. The prototype's final model-phoneme strings matched
the native Rust frontend for all 60 and for ten focused punctuation and
abbreviation controls. Its narrow mapper accepted 13 of the 60 and 5 of the 10
controls; every accepted mapping exactly matched the native source and phoneme
UTF-8 byte ranges. This sample does not estimate real-book coverage, prove
complete semantic equivalence, or establish acoustic word boundaries.
Native results, including ranges, are retained in
[holdout](native-frontend-holdout.json) and [controls](native-frontend-controls.json).

The combined Chromium probe synthesized “The lighthouse shines brightly.”
from text using the new WASM frontend, ONNX Runtime Web and the local instrumented
Leokani graph. It produced the same model phonemes as the native frontend and
58,800 PCM samples at 24 kHz. Comparing browser float PCM against the native
16-bit WAV gave mean absolute difference 0.0000139, RMS 0.0000171 and maximum
0.0000411. Native inference exited successfully but emitted duplicate ONNX
schema registration warnings with the local system runtime. The comparison is
one synthetic sentence and includes WAV quantization; neither sample was heard
or independently annotated. [Browser result](text-browser.json) and
[native run](text-native.json) are retained; PCM and WAV are local build outputs.

The full eSpeak data build produced a roughly 30 MiB WASM. An experimental build
retaining English dictionaries and voice definitions produced a 1.3 MiB WASM
and passed the same 60 raw and 60 final-phoneme comparisons. This does not prove
behavior for non-English or embedded foreign words; use of the reduced package
in the app needs broader corpus testing, clear language policy, load/memory and
physical-phone measurements. Neither build has been integrated or distributed.
GPL obligations for eSpeak and the model's non-commercial terms require review
before distribution. The probe does not guarantee rejection of every unmapped
model token and does not implement playback, cancellation, model caching,
sentence seams, or validated word timing.

## Reproduction

The isolated [build script](../../prototypes/leokani-web-probe/espeak/build.sh)
expects a clean pinned source checkout, matching built voice data, and an
already provisioned Emscripten SDK. It refuses an existing output directory.
The tested SDK was extracted into `rust-mobile/target-espeak-web-sdk` from
Ubuntu `.deb` packages; no system package was installed. [Package hashes](sdk-package-sha256.txt)
and [artifact/source hashes](artifact-sha256.txt) are recorded. The reduced
build was reproduced in a second directory with identical output hashes.
The recipe now defaults to the full dictionary set; that build was reproduced
in a fresh directory with identical JS and WASM hashes. Set
`ESPEAK_DATA_MODE=reduced` only for the smaller experiment; reader staging
rejects it because it can omit other scripts.
To save storage the extracted SDK may be absent. Restore it offline from the
retained, hash-verified packages with `bash rust-mobile/scripts/restore-espeak-web-sdk.sh`;
the script refuses to overwrite an existing SDK. Emscripten recreates its
small generated caches as needed. The restore script, `emcc --version`, and a
minimal C-to-Wasm compile passed after cleanup; a full voice rebuild was not
repeated.
For this local layout:

```sh
ESPEAK_SRC=/tmp/epub-espeak-ng \
ESPEAK_DATA_PARENT=/tmp/epub-espeak-host \
EMSCRIPTEN_ROOT="$PWD/rust-mobile/target-espeak-web-sdk/sdk/usr/share/emscripten" \
EM_CONFIG="$PWD/rust-mobile/target-espeak-web-sdk/emconfig" \
EM_CACHE="$PWD/rust-mobile/target-espeak-web-sdk/sdk/usr/share/emscripten/cache" \
LD_LIBRARY_PATH="$PWD/rust-mobile/target-espeak-web-sdk/sdk/usr/lib/x86_64-linux-gnu" \
OUTPUT_DIR="$PWD/rust-mobile/target-espeak-web-new" \
bash rust-mobile/prototypes/leokani-web-probe/espeak/build.sh
```

To rerun the holdout with the recorded local SDK and native eSpeak bundle:

```sh
PROBE_DIR="$PWD/rust-mobile/prototypes/leokani-web-probe"
WASM_DIR="$PWD/rust-mobile/target-espeak-web-build-check"
python3 -c 'import json; print(json.dumps([x[1] for x in json.load(open("rust-mobile/benchmarks/fixtures/g2p-holdout.json"))], ensure_ascii=False))' > /tmp/espeak-web-inputs.json
python3 "$PROBE_DIR/espeak/compare-native.py" /tmp/narrator-espeak-bundle31/libespeak-ng.so /tmp/narrator-espeak-bundle31 /tmp/espeak-web-inputs.json > /tmp/espeak-web-native-raw.json
CARGO_TARGET_DIR="$PWD/rust-mobile/target" cargo run --locked --offline --release --manifest-path "$PROBE_DIR/espeak/native-ref/Cargo.toml" -- /tmp/narrator-espeak-bundle31/libespeak-ng.so /tmp/narrator-espeak-bundle31 /tmp/espeak-web-inputs.json > /tmp/espeak-web-native-frontend.json
BENCH_CHROMIUM_PATH=/path/to/chromium node "$PROBE_DIR/espeak/compare-browser.mjs" "$WASM_DIR/espeak-probe.mjs" "$WASM_DIR/espeak-probe.wasm" /tmp/espeak-web-inputs.json /tmp/espeak-web-native-raw.json
BENCH_CHROMIUM_PATH=/path/to/chromium node "$PROBE_DIR/espeak/compare-frontend.mjs" "$WASM_DIR/espeak-probe.mjs" "$WASM_DIR/espeak-probe.wasm" /tmp/espeak-web-inputs.json /tmp/espeak-web-native-frontend.json
BENCH_CHROMIUM_PATH=/path/to/chromium LEOKANI_ESPEAK_DIR="$WASM_DIR" LEOKANI_TEXT='The lighthouse shines brightly.' node "$PROBE_DIR/run.mjs" /tmp/espeak-web-output.f32le
node --test "$PROBE_DIR/test-decoder.mjs"
```

The reference scripts and generated Emscripten binaries are local test
artifacts; the probe must not be mistaken for a complete, production-ready
TTS frontend.
