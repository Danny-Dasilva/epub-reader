# Experimental Phonon long-sentence output

`benchmark-phonon-long-stream` is default-off and requires the existing
benchmark feature. The normal app is unchanged. Phonon's aligner supports at
most 480,000 samples (20 seconds at 24 kHz); previously the serial path still
buffered all output of a longer sentence before failing alignment and starting
output. The experimental path retains up to that many samples, preserving the
existing whole-sentence alignment path at or below the limit. Once a subsequent
chunk crosses the limit, it emits the validated prefix and subsequent valid
chunks in sample order through the existing bounded PCM queue, without word
ranges and with the existing sentence-level unavailable-highlighting warning.
The benchmark hashes each generated chunk during generation and emits a
`long_streamed` synthesis-complete event; hashing can perturb timing. It does
not trim, crossfade or alter PCM samples. Cancellation or output queue
rejection stops emission. A later model or nonfinite-sample error can occur
after earlier pieces have been queued; the existing ordered error/drain path
presents the accepted prefix before reporting failure, unless playback is
cancelled or the output itself fails. This tradeoff is experimental.

Each piece has contiguous sample bounds and the same chapter, sentence and
warning metadata. The UI selects a sentence only when its chapter or sentence
changes, and the tracker checkpoints that same sentence, so segment boundaries
should not by themselves change the selection or warning. The queue reports a
late error only after prior PCM events, and its normal synthesis-error handling
drains accepted audio. This is source-level reasoning and a host queue test,
not evidence of actual audible continuity or UI behavior.

Twenty-four host tests passed, including the shared queue tests and seven focused
long-stream/transport tests for threshold edges, exact sample order, an output
rejection, nonfinite input before and after streaming starts, bounded-queue
cancellation, same-sentence warning metadata and late-error ordering. Run:

```sh
printf '%s\n' '#[path = "/absolute/path/to/rust-mobile/apps/android/src/phonon_long_stream.rs"]' 'mod phonon_long_stream;' > /tmp/long-stream-test.rs
rustc +1.97.1 --test /tmp/long-stream-test.rs -o /tmp/long-stream-test
/tmp/long-stream-test
```

Android `cargo +1.97.1 check --locked --offline --profile benchmark --target
aarch64-linux-android` passed for the default feature set and for
`--features benchmark-phonon-long-stream,benchmark-lazy-align,experimental-phonon-chapter-headings`
with NDK 27.1.12297006. The experiment deliberately conflicts with the
other alignment pipeline, cold overlap and sentence staging experiments.
The speech-model sample rate is checked before producer/output startup and
must be 24 kHz, so the 480,000-frame limit matches the aligner contract.
Buffer length is capped at the CTC sample limit before streaming; Vec capacity,
the model's current output chunk, queue allocations, AudioTrack and model
memory are additional. It does not constrain a single model-emitted chunk or
claim a measured process-memory bound.

No APK was built for this change and no real inference, emulator playback,
latency, memory, energy, acoustic timing, or listening test was performed.
Do not enable by default without long-phrase and failure/cancellation
integration tests, representative physical devices, and listening evaluation.

## Cancellation during chunk validation

The experimental path now validates model chunks in at most 12,000-frame
blocks, checking session cancellation between blocks and before emitting the
crossing chunk. This preserves whole-chunk validation before releasing the
buffered prefix, including when the crossing chunk contains a nonfinite sample.
The cancellation checks also cover a cancellation after prefix emission but
before the next chunk is queued. Twenty-six standalone helper/queue tests
passed, including these two added cases; Android aarch64 type-checking passed
with `benchmark-phonon-long-stream`, `benchmark-lazy-align`, and
`experimental-phonon-chapter-headings` enabled together. A model inference
already in progress and an individual allocation remain non-preemptible. No
APK, device playback, latency or audible-quality test was performed for this
revision.
