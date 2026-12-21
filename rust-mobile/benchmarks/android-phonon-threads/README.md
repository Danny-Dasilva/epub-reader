# Standalone Android Phonon thread-width probe

This diagnostic compares Phonon CPU widths in **fresh standalone processes**;
it is not the Android reader, playback, alignment, or a quality test. Set
`RAYON_NUM_THREADS` in the process environment and pass the same expected
positive width. The executable explicitly initializes Rayon and xn's own pool
before loading the model, reports their actual widths, and fails on a mismatch
or when `XN_THREADPOOL=0` disables xn's pool. Pool initialization is timed
separately from model loading and synthesis. Each process runs one text three
times, measuring first PCM and complete PCM, and hashing the unmodified f32
samples. An optional output path saves the first PCM in little-endian f32;
creation fails if the file already exists.

Build from this directory using the Android NDK and an isolated target directory:

```sh
export ANDROID_NDK_HOME=/absolute/path/to/android-ndk
export NARRATOR_NDK_BIN="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NARRATOR_NDK_BIN/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$NARRATOR_NDK_BIN/aarch64-linux-android26-clang"
export AR_aarch64_linux_android="$NARRATOR_NDK_BIN/llvm-ar"
export CARGO_TARGET_DIR=/tmp/narrator-phonon-thread-target
cargo +1.97.1 build --locked --offline --release --target aarch64-linux-android
```

Copy the executable and complete, license-compliant Phonon checkpoint to an
isolated device directory. Example process invocation from an Android shell,
with an existing writable directory and a new output path:

```sh
RAYON_NUM_THREADS=4 /data/local/tmp/narrator-study/android-phonon-thread-study \
  /data/local/tmp/narrator-study/model 'The lighthouse shines brightly.' 4 \
  /data/local/tmp/narrator-study/pcm-4-first.f32
```

Use a new process and output file for each trial. Counterbalance width order,
identify device, model and executable hashes, and record cache, load, clock,
thermal and power conditions. Different widths can change generated PCM and
duration, so evaluate alignment on each exact PCM and listen to the output;
matching sample counts do not prove waveform equivalence. This probe excludes
alignment, audio output, UI, real-time contention, energy and thermal behavior.
It initializes pools eagerly unlike the app, so its timings are not direct
app startup or first-audible measurements. Never choose a production width
from desktop or translated-emulator results alone.
