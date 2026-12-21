# Narrator Rust / Android

This directory contains the in-progress Android-first implementation. The
existing Next.js app remains at the repository root. This is not yet a
feature-complete replacement: Android playback, word timing, animation,
library persistence, background media playback, and data migration still need
validation on real devices.

See the [Android-first architecture recommendation](ANDROID_FIRST_RECOMMENDATION.md)
for framework choices, narration and highlighting design, and device-test gates.

## Components

- `crates/reader-epub`: EPUB import and structured reader data. Offsets are
  UTF-8 bytes; they are not JavaScript UTF-16 offsets. Ruby base text is kept,
  but ruby pronunciation annotations are not yet displayed or narrated.
  Explicit `<pre>` line breaks are retained as separate reading blocks; the
  sentence-based layouts do not yet preserve exact indentation or spacing.
- `crates/reader-tts`: local Leokani and Phonon inference. The instrumented
  Leokani graph exposes model durations and the contextual phonemizer can map
  supported text back to source words; fallback text may lack word timing.
  These durations have not been validated as acoustic boundaries. Phonon's
  stream does not itself expose word timestamps.
- `crates/reader-audio`: bounded PCM buffering, sample timeline and CTC
  alignment primitives. The acoustic model is a separate component.
- `crates/reader-align`: experimental offline English CTC alignment for Phonon;
  it requires an explicitly supplied acoustic model and spoken-text mapping.
- `crates/reader-library`: local EPUB and reading-progress storage plus import
  of legacy web backups. Android integration requires device validation.
- `crates/reader-search`: case-insensitive book search returning offsets into
  the original UTF-8 text. It is not full Unicode case folding.
- `apps/android`: experimental GPUI Android host; see its README for build and
  checkpoint setup. The Android platform bridge is pinned to specific upstream
  revisions and requires its accompanying license notices.
- `apps/desktop`: an early GPUI desktop client with native CPAL audio. Actual
  audio hardware, other desktop platforms and feature parity need testing.
- `apps/web`: a WebAssembly reader prototype with a local library, Phonon
  playback, and experimental Sky and Leokani voices. All offer optional
  experimental word highlighting; full layout and acoustic validation remain
  outstanding. See its README for model setup and limitations.
- `benchmarks`: reproduction instructions and raw desktop measurements. The
  Android performance and sound-quality comparisons are still outstanding.

Run host tests with `cargo test --workspace` from this directory. For Android,
follow `apps/android/README.md`; the mobile build uses a separate workspace.
Checkpoints are not committed.

## Existing web library

The web app stores parsed content in IndexedDB, not the original EPUB archive.
`tools/export-web-library.js` exports that local content and progress without
deleting it. Run the script in the browser console while the existing app is
open at its original URL, then choose **Import web backup** in the Android
library. The backup contains book text and reading history; store it privately.
Exported preferences are preserved. In the Android reader, the explicit
**Apply imported appearance** control can apply a recognized theme and text
size from the most recently imported backup; unsupported or missing fields
leave the current setting unchanged. Importing does not automatically change
settings. A separate **Apply imported follow** control applies recognized web
auto-scroll and top/center settings; missing or invalid fields leave the
corresponding Android preference unchanged. Android can temporarily suspend
follow after manual scrolling even when the saved preference is on. The
controls have not yet been validated on a physical Android device. `tools/test-web-export.mjs` exercises
export and import with a synthetic browser library; it does not touch a real
library.

Android stopped chapter preparation retains complete speech in a bounded,
unlinked app-private temporary disk spool with a bounded memory fallback.
The spool is capped at 32 MiB and may be smaller when storage is low; it
does not guarantee full-chapter retention. Cache invalidation can discard
prepared speech. See `benchmarks/results/emulator-default-preload-disk/`.

The Android pre-alpha build includes the accessibility bridge by default.
A chapter-slider emulator check passed, but TalkBack traversal and physical
device behavior still need validation. See
`benchmarks/results/emulator-default-accessibility/`.

## Speech models

Phonon 31M English, Paradee 8M v1.3, Kale Nano and Chotu-TTS v0.3 are
distributed under Apache-2.0. Leokani TTS 7M is
distributed under CC BY-NC 4.0, with additional model-card terms and separate
G2P attribution requirements. Review the original model cards and notices
before distributing an app or models:

- <https://huggingface.co/gradium/phonon-31m-en>
- <https://huggingface.co/milliwattlabs/leokani-tts-7M>
- <https://huggingface.co/KingNish/Chotu-TTS-v0.3>

The choice of model must not imply the presence of accurate timestamps. A
duration-derived or acoustic alignment needs to be checked against actual
spoken output and the output device's playback clock.
