# Phonon CPU thread experiment

Exploratory desktop measurement, 2026-11-08. This is **not an Android result**. The host was an AMD Ryzen Threadripper 7970X, 32 cores / 64 logical CPUs; the workload was Phonon 31m English Q8 and `The lighthouse shines brightly.` Each fresh process loaded the model and synthesized that sentence three times. The two processes per setting were run in order 1, 2, 4, 8, default, default, 8, 4, 2, 1. Shared machine load, CPU frequency, thermal state, and page cache were not controlled. Times are milliseconds and CPU is seconds of process user time.

| `RAYON_NUM_THREADS` | Cold first PCM, A/B | Warm first PCM, range | Process user CPU, A/B | Samples per synthesis |
| --- | --- | --- | --- | --- |
| 1 | 1414 / 1398 | 137–139 | 3.41 / 3.42 | 55,680 |
| 2 | 735 / 735 | 76–78 | 3.63 / 3.60 | 55,680 |
| 4 | 398 / 397 | 44–48 | 4.04 / 3.90 | 53,760 |
| 8 | 317 / 312 | 38–39 | 5.67 / 5.66 | 53,760 |
| unset | 770 / 746 | 81–86 | 54.02 / 54.68 | 53,760 |

First PCM is measured from starting synthesis, excluding model load. Warm range covers the second and third syntheses across both processes. All runs generated 24 kHz audio. The default's excessive host CPU consumption and the fast 8-thread result justify testing bounded pools on phones; neither establishes the best Android configuration, sustained speed, power consumption, or impact on UI and alignment. The small number of runs and one short sentence preclude broad performance claims.

**Audio changed:** 1 and 2 threads produced 80 ms more samples than 4, 8, and default. The WAV bytes also differed across thread counts, and between the two 8-thread and default processes. Equal lengths do not prove equal audio or equivalent quality. The first synthesized WAV and JSON output from each process are included for listening and re-alignment. Test word alignment against the exact generated PCM, and assess sentence transitions, quality, repeatability, and long-run thermal behavior on real devices before adopting a setting.

The pinned `xn` 0.2.13 uses `RAYON_NUM_THREADS` for its own worker-pool width as well as Rayon; if unset, its `get_num_threads()` uses `num_cpus::get()`. Its own pool, enabled by default, is constructed lazily and its width is then fixed. The current `reader-tts` Phonon wrapper does not set this. Configure before the first tensor operation and consider other users of Rayon and CPU cores; do not expect a late change to resize an existing pool. The first caller participates in the xn pool, which creates width minus one workers. This experiment changes only the process environment, not production code.

## Reproduction

From the repository root with the same existing release benchmark and model, and a fresh empty `OUT` directory:

```bash
OUT=/tmp/phonon-threads-repeat
mkdir "$OUT"
for entry in 1-a 2-a 4-a 8-a default-a default-b 8-b 4-b 2-b 1-b; do
  threads=${entry%-*}
  if [ "$threads" = default ]; then
    env -u RAYON_NUM_THREADS BENCH_REPEATS=3 /usr/bin/time -f '%e %U %S %M' -o "$OUT/$entry.time" \
      rust-mobile/target/release/phonon-benchmark rust-mobile/assets/android/models/phonon-31m-en \
      'The lighthouse shines brightly.' "$OUT/$entry.wav" > "$OUT/$entry.json"
  else
    env RAYON_NUM_THREADS="$threads" BENCH_REPEATS=3 /usr/bin/time -f '%e %U %S %M' -o "$OUT/$entry.time" \
      rust-mobile/target/release/phonon-benchmark rust-mobile/assets/android/models/phonon-31m-en \
      'The lighthouse shines brightly.' "$OUT/$entry.wav" > "$OUT/$entry.json"
  fi
done
```

Each `.time` contains process elapsed seconds, user seconds, system seconds, and maximum RSS in KiB. WAV is the first synthesis in the process; JSON includes all three. Model artifacts and benchmark binary were identified after the run, not verified before it:

```text
22ab26f77f45a6280d3acbc8dd4d160b4a55c78c50caa15767d6c1a720a58eca  phonon-benchmark
7062ea376e6b158543c8abec8e5af67df171c49ad70eb7e2a0fb25c16f265e06  config.json
f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18  default-voice.safetensors
a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae  model.q8.gguf
691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936  tokenizer.json
```
