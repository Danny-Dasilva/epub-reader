# Long Phonon sentence alignment: implementation investigation

Current Android playback synthesizes the complete sentence and retains its PCM.
For Phonon, `Wav2VecAligner::align_24khz` rejects audio longer than 20 seconds,
as does the shared CTC preprocessing function. Playback continues after that
error, but the sentence has no word highlights. This limit is a real coverage
gap, not an indication that the sentence audio was truncated. Android's
experimental pipeline feature has a different 20-second PCM bound and can
reject the sentence itself; it must not be confused with the shipped path.

Merely raising the limit is not a safe Android fix. The model has a transformer
encoder whose memory and compute grow with input duration, and the existing
CTC Viterbi backtrace stores one byte per `acoustic frames * (2 * tokens + 1)`
cell, capped at 16,000,000 cells. The current synthesis buffer is itself not
bounded to 20 seconds in the shipped path. Peak model activations, concurrent
PCM, logits, backtrace, and inference time need a shared device budget. No
representative phone measurement yet establishes a safe larger limit.

## Candidate: windowed acoustic emissions and one global alignment

This is an experiment, not a shipping recommendation. Keep the original full
sentence's synthesized PCM unchanged; do not independently synthesize text
pieces or guess a transcript split. Normalize and resample the complete bounded
PCM once, then infer overlapping windows of the normalized 16 kHz signal.
Stitch interior CTC emission frames in order and run the existing Viterbi
algorithm **once** over the complete normalized spoken transcript. This avoids
requiring an oracle to decide which words belong to each window. On success,
convert the resulting source and sample ranges with the existing checks; on
any unsupported transcript, cancellation, resource limit, model error, or
invalid range, play the original audio and retain the existing warning and
no-word-highlight behavior.

The checked-in unsigned ONNX model's feature-extractor convolution kernels
are `[10, 3, 3, 3, 3, 2, 2]`, with strides `[5, 2, 2, 2, 2, 2, 2]` and no
padding. This gives a 320-sample stride and a 400-sample receptive field at
16 kHz. A window origin that is a multiple of 320 samples therefore shares
the same convolution frame grid as the full utterance. Its positional
convolution has kernel 128 with 64-sample-frame padding on both sides; a
window also needs enough acoustic-frame context to keep positional-convolution
edges out of the retained interior. An initial offline experiment could use
10-second windows, 2 seconds of context at each internal edge, and a 6-second
hop. These are **test parameters**, not validated minimums: the transformer
attends beyond that context. The graph also contains an
`InstanceNormalization` in its first feature-extractor layer, so per-window
inference has a different normalization extent from full-utterance inference.
Match every retained frame to its global index, preserve each frame exactly
once, and reject missing, duplicate, non-finite, or incorrectly shaped output.
The first and last windows require explicit edge handling. Compare the
resulting frame count and source/PCM boundaries to full-utterance inference
for inputs within the existing limit. Do not assume equal logits or equal
word times just because convolution frame grids agree.

Bound window input and model concurrency; set an explicit maximum full PCM
duration and metadata budget only after measuring devices. Before allocating
the logits or backtrace, use checked arithmetic for the sample count, output
frame count, vocabulary size, and `(2 * token_count + 1) * frame_count`; reject
the job if any budget or the existing 16-million-cell cap is exceeded. The
experimental pipeline can hold multiple PCM buffers, so its separate bounds
must account for this work rather than multiplying the same budget per worker.
Check cancellation between windows and before queue publication. If inference
itself cannot be interrupted, a stale session must be unable to publish and
must not block a new output session indefinitely.

## Required evidence before integration

1. Implement the candidate behind an opt-in benchmark feature in
   `reader-align`, without changing Android's production path. Verify model
   shapes, global resampling/normalization equivalence, exact grid stitching,
   source-byte/grapheme bounds, long-duration and overflow limits, cancellation,
   and failure fallback with deterministic fixtures.
2. Compare stitched emissions and word boundaries with full-utterance CTC on
   several real Phonon utterances below 20 seconds, including boundaries near
   window seams. The existing [prefix experiment](phonon-prefix-oracle/README.md)
   already found up to 620 ms divergence from full alignment even when an
   oracle supplied the correct transcript prefix; structural validity alone
   is not an adequate acceptance test. A full alignment is still an estimate,
   not ground truth.
3. Collect manually annotated onset/offset references for real single-utterance
   Phonon audio above 20 seconds with punctuation, repeated words, numbers,
   pauses, and difficult seam positions. Set and report acceptance thresholds,
   failures, and coverage before selecting window and overlap sizes. Confirm
   audio bytes are unchanged and listen for prosody and sentence transitions.
4. Measure peak RSS, native allocations, first audible output, inference time,
   power/thermal behavior, cancellation and underruns on representative
   lower- and higher-end physical Android devices. Only promote if accuracy
   and bounded-resource targets are met; otherwise retain audio with the
   existing honest highlighting warning.

No new model inference or physical-device measurement was performed in this
investigation. The ONNX convolution attributes were read from the local
`rust-mobile/models/wav2vec2-ctc/model_uint8.onnx` graph; model provenance and
hashes are recorded in `crates/reader-align/README.md`.
