# Recent long-sentence startup experiment

The default behavior waits for the exact sentence being prepared to enter the cache. An opt-in `experimental-long-preload-interrupt` candidate instead cancels and streams the selected Leokani sentence when the actual model token count selects chunked synthesis and that synthesis started within the preceding 500 ms. Unknown, short, older and later-prefix work retain the existing handoff. The candidate remains **off by default**.

On separate silent Android 15 x86-64 emulators with ARM translation and the same synthetic 100-word sentence, Play was requested either immediately or 12 seconds after background synthesis began. Times are from the Play-request log to first output submission:

| Policy | Immediate Play | Play after 12 s |
| --- | ---: | ---: |
| Wait for preloader | 24.884 s | 12.198 s |
| Always interrupt Leokani handoff | 15.897 s | 15.339 s |
| Recent-long candidate | 15.510 s | 12.144 s |

Each cell is one unpaired translated-emulator run, not a latency distribution or time to audible sound. The [early candidate trace](candidate-early/delay-0.0/events.log) shows interruption and a cache miss; the [late trace](candidate-late/delay-12.0/events.log) shows a cache hit without interruption. A separate [short-sentence trace](candidate-short/events.log) preserved the handoff and reached output in 5.629 s. All sampled crash buffers were empty. The 100-word fixture is synthetic; the 500 ms window is a conservative experimental threshold, not a device-calibrated optimum.

Three host policy tests cover age, sentence identity, replacement, contention and poisoning; four existing handoff tests passed. Candidate and default Android ARM64 builds and a no-default-feature candidate check passed. A prior [cache-versus-stream comparison](../emulator-long-preload-compare/README.md) matched PCM and timing hashes for a different long synthetic sentence; it does not establish audible quality or timing for this candidate. More sentence lengths, early and late interactions, cancellation races, energy, listening, independent word labels and Moto performance remain unverified.

In one [exit run](candidate-exit/delay-0.0/events.log), the reader returned to the [library](candidate-exit/delay-0.0/after.png) immediately after the candidate requested interruption; no first-output marker appeared during the following 35 seconds and the crash buffer was empty. This is one navigation scenario, not proof of all cancellation races. An [initial exit run](candidate-exit-initial/delay-0.0/events.log) observed only 10 seconds, shorter than the measured candidate startup.

The [diagnostic build](build-candidate.sh) restored the prior normal APK (`2e9e7258518b86bdb5abf13e5321774f09a5bae142c91446ef80ff0148c37ac6`) and staged native library. The rebuilt default native binary differed byte-for-byte after source changes, so the restored APK is the previously verified build, not a package of the new source. The candidate diagnostic APK was `68f4e60acd73083c3cce7c0b4fbb14dbf6d65eedbae086c21597a26760dcb5cf`; it is not the normal app. The [runner](run.py) creates disposable AVDs and uses a private ADB server.
