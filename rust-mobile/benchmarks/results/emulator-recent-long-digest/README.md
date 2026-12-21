# Recent long-preload interruption: output comparison

The experimental interruption remains **off by default**. These are isolated, silent x86_64 Android emulator runs translating the arm64 app, using the bundled Leokani model and a synthetic sentence of 100 repetitions of “word”. They do not measure sound quality, real-word alignment accuracy, natural transitions, or Moto performance. Each variant was run once, so startup numbers are illustrative rather than a benchmark distribution.

| Path | Native tokens | Play to first output submission | Frames | Word records |
| --- | ---: | ---: | ---: | ---: |
| Existing wait and cached playback | 600 | 24.469 s | 734,400 | 100 |
| Experimental recent interruption and streamed playback | 600 | 16.401 s | 734,400 | 100 |

Both paths produced PCM SHA-256 `e88ecd4e29745f02a318f7ceeaeaa164c066ad4b4657fdf5880caa808c800dfe` and word timing SHA-256 `ea3c040bd976827abb7255e92b6765587e4e23903a43baaa95bb8a72ff14b092`. Hashes cover the generated f32 samples and word ranges/timing records respectively, not actual speaker output. The comparison is reproducible from the saved logs using `python3 compare.py`. Both emulator crash buffers were empty.

The diagnostic builds enable output hashing and native token-count logging; the experimental build additionally enables `experimental-long-preload-interrupt`. Their build and APK hashes are recorded alongside their logs. The ordinary APK was restored after the builds; the rebuilt default native library differed from the library saved with that APK, so this experiment does not claim that APK represents the latest source. The diagnostic APKs are temporary and are removed after validation.

The Moto was absent from the local ADB server. Before enabling the candidate by default, test varied real sentences and boundary cases, cancellation/lifecycle races, power and performance on the phone, audible sentence transitions, and independently measured word boundaries. See the [parity and UX audit](../parity-ux-audit-2026-11-17/README.md) for wider outstanding work.

## Cutoff checks

Native Android token logging classified the 66-word fixture as 396 tokens and kept its in-progress cached synthesis; Play to first output was 33.254 s. The 67-word fixture was 402 tokens, triggered interruption and streaming, and reached first output in 19.742 s. Both emitted the expected full digest and had empty crash buffers. These are different sentences and individual emulator samples; they are not an apples-to-apples estimate of the interruption's benefit. The slow sub-cutoff result deserves investigation.

Run these checks with `NARRATOR_HANDOFF_VARIANT=below NARRATOR_WORDS=66` and `NARRATOR_HANDOFF_VARIANT=above NARRATOR_WORDS=67`, respectively, setting `NARRATOR_HANDOFF_APK` to the candidate diagnostic APK before invoking `run.py`.
