# Isolated host density normalization

The experimental SurfaceView host passed callback density to GPUI and also
stored it separately for platform-view touch hit testing. The GPUI window
rejects non-finite or non-positive density updates, but the actor previously
published the invalid value to the hit-test path anyway. This is a
source-derived inconsistency, not a reproduced Android failure.

The prototype now normalizes density on the render thread before using it for
window creation/update and publishing it for hit testing. Invalid values retain
the last committed valid density, or use 1.0 before a density has been
committed. It no longer changes the untagged hit-test scale merely when a
surface command is queued. The production NativeActivity host is unchanged.

Two standalone `host_scale.rs` tests passed for valid, unchanged, and invalid
densities and the initial fallback. An offline locked Android ARM64 release
`cargo +1.97.1 check` passed for the prototype using NDK 27.1.12297006 and a
fresh isolated target directory. [Source hashes](source-hashes.sha256) cover
only the four changed source files, not dependencies or toolchain provenance.
No Android runtime or rendering/hit-testing measurement was performed.

This does not prove input and layout are synchronized during concurrent
surface transitions, nor does it resolve activity relaunch, GPU presentation
retirement, IME acknowledgment, or the prototype fail-stop behavior.
