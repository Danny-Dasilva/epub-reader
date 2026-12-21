# Android long-sentence playback and seeking

## Decoder threads

The same diagnostic APK ran first with three Leokani inference threads and then with two, on one four-CPU Android 15 emulator with ARM64 translation and muted output. Each trial started with two cached sentences, the same 672-word third sentence rendering, 1.05× generation and 2× playback.

| Measurement | Two threads | Three threads |
| --- | ---: | ---: |
| Play to first AudioTrack write | 0.277 s | 0.572 s |
| Play to start of sentence three | 12.460 s | 13.538 s |
| Total measured decode time for sentence three | 108.910 s | 99.724 s |
| Median full-run chunk decode time | 11.248 s | 10.360 s |
| Chapter completion after test polling began | 125.423 s | 118.660 s |
| Audio wait notices | 6 | 2 |
| AudioTrack underruns before drain | 9 | 4 |

A full chunk supplied 10.125 seconds of playback at 2×. When the AudioTrack head reached the end of the available long-sentence audio, the next chunk began output within 122 ms of the decoder producing it. Both trials completed the chapter at 100% and submitted 4,997,280 frames. The streamed PCM and timing hashes matched, including all 672 word intervals. The queue and duration readouts continued to identify the sentence being prepared. [Thread comparison log](../../../target/android-leokani-thread-parity/playback.log) · [Chunk timings and output offsets](../../../target/android-leokani-thread-parity/metrics.json)

Android now selects three inference threads with at least four available CPUs and one thread on smaller allocations. The standard path disables idle spinning for multithreaded inference. The comparison measures one pair of emulator runs. Physical throughput, thermal behavior and battery use remain unmeasured.

## Seeking during synthesis

An actual tap on the chapter track moved playback from the third sentence to the final sentence while Leokani was rendering the next chunk. The baseline and updated diagnostic APKs both used two inference threads for this comparison. A third trial ran the updated APK with its regular thread allocation.

| Measurement | Baseline, two threads | Updated, two threads | Updated, default three threads |
| --- | ---: | ---: | ---: |
| Tap to first AudioTrack write at the selected sentence | 7.905 s | 0.976 s | 0.658 s |
| Tap to chapter completion | 8.973 s | 2.165 s | 1.838 s |
| Tap to request termination of the old Leokani inference | — | 0.135 s | 0.122 s |

In all three trials, the chapter track selected sentence 13 at 92% and the reader finished it at 100%. The new job submitted 25,800 frames for sentence 13. No further chunk from sentence three reached output after the tap. The updated builds sent the termination signal only to the old job, and every crash buffer was empty. Nine Rust cancellation tests passed, including an old job getting cancelled twice while a replacement remains active. [Seek comparison log](../../../target/android-leokani-thread-parity/seek-match/results.log) · [Seek timings](../../../target/android-leokani-thread-parity/seek-match/metrics.json) · [Chapter after the seek](../../../target/android-leokani-thread-parity/seek-match/matched-default/finished.png) · [Cancellation tests](../../../target/android-leokani-thread-parity/active-queue-tests.log)

## Release verification

The updated diagnostic build selected three threads without an override in a full 2× repeat. It completed the chapter with one wait notice and one underrun between sentences two and three. The third sentence stayed continuous in this run. It matched the previous 4,684,200-sample PCM digest and 672 word-interval digest and submitted the same 4,997,280 frames across the chapter. [Full repeat log](../../../target/android-leokani-thread-parity/default-stress/playback.log) · [Full repeat metrics](../../../target/android-leokani-thread-parity/default-stress/metrics.json)

The standard APK SHA-256 is `67c104115af45688b30c28b056144340b45f413f77b92703242efccb010838a8`. The package passed v2/v3 signing, 16 KiB ZIP alignment and staged-asset verification. The ARM64 no-default-features check passed. The builds reused the existing Cargo target and the disposable emulator disks used RAM-backed storage. [Signed APK](../../../target/android-leokani-thread-parity/app-debug.apk) · [Package checks](../../../target/android-leokani-thread-parity/standard-package.log) · [ARM64 check](../../../target/android-leokani-thread-parity/no-default-check.log)

The standard APK scored **9/10 on the emulator visual rubric**. All 20 portrait, eight landscape and three shared EPUB checks passed. At 320 dp and 175% text, all seven controls fit on one row, with 374 dp of reading space while stopped and 218 dp with Details open. Typography and contrast, track clarity, reading space and controls each scored 2/2. Consistency with the original scored 1/2 because transport and cache readouts still differ. [Portrait output](../../../target/android-leokani-thread-parity/score-portrait.log) · [Landscape output](../../../target/android-leokani-thread-parity/score-landscape.log) · [Shared EPUB output](../../../target/android-leokani-thread-parity/score-shared.log) · [Active word and queue](../../../target/android-leokani-thread-parity/score-shared/shared/active.png)

Four Continue reading checks passed on the same APK. Opening the saved position produced zero PCM frames until Play. In the manual Play and Resume recordings at 1×, all four measured joins added zero samples beyond the reference pauses. All 15 crash buffers across the verification runs were empty. ADB listed zero physical devices. Moto performance, physical listening, independent word-boundary validation and full cross-client parity remain open. [Continue reading output](../../../target/android-leokani-thread-parity/digital.log) · [Waveform matches](../../../target/android-leokani-thread-parity/digital/results.json)
