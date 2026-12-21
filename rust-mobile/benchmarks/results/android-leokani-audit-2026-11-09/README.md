# Android Leokani playback review

The normal path synthesizes sentences independently. Sentences whose phoneme
sequence exceeds the model limit use bounded phoneme chunks; each chunk is
sent through the bounded PCM queue in source order. Word ranges are attached
only when source-to-phoneme provenance is verified and model-token intervals
pass the mapping checks. Unsupported, incomplete, zero-duration or unsafe
source groups are omitted, and the reader is told that some words cannot be
highlighted. Queue and timing safeguards do not prove that model durations
match actual acoustic word boundaries.

The available seam-comparison recordings and metrics do not establish that
independent sentences sound natural or that a model-token boundary matches a
spoken-word boundary. The experimental context-primed path remains gated, and
there is no recorded blinded human listening result. Existing translated
emulator observations do not establish physical-speaker, Bluetooth, device
latency, underrun, battery, or thermal behavior. Independent human annotation
and representative phone tests remain necessary.

This was a source and existing-evidence review, not a new audio run. No
verified deterministic user-facing defect was identified, so no playback or
alignment behavior was changed. Against the full cross-platform objective,
roughly 4/10 remains an appropriate provisional assessment, not a validated
score: Android device/audio work and desktop/web feature parity are incomplete.
