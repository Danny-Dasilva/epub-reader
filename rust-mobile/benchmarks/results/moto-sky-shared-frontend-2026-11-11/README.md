# Shared Sky eSpeak frontend check

On 2026-11-11, `reader-tts`'s new `Espeak::phonemize_sky` method ran in a
standalone executable under the reader app UID on the Moto, using the
installed eSpeak library and data. It matched the previously captured web
phonemes exactly for “The bright lighthouse shines.”, “Hello, world!”, and
“Dr. Smith paid $12.50, then left!”. The executable SHA-256 was
`3a87311847bfa6b215f87b27ea37c12deef173b74be6f4ba834f2f9c1875d895`.
Temporary files were removed from the device afterward.

The shared normalization and chunking code passed six host tests through the
isolated probe; eight fixed chunk fixtures matched the web splitter after the
refactor. The Android reader's native build also succeeded. These checks do
not exercise the reader UI, concurrent eSpeak usage, model inference through
the shared crate, word timing, audio output, long text or broader Unicode.
Sky remains unavailable as a reader voice.

An updated executable (SHA-256
`ce9edbda865217107fc872e29cf398c4fc746e9e7cd66e7ed5c4a6bb6451510f`)
also ran four threads, each alternating six fixed-text Sky and existing
frontend conversions. All outputs matched the corresponding single-threaded
results. This is a bounded stress check inside one standalone process, not a
reader playback or model-lifecycle test. Its temporary files were removed.
