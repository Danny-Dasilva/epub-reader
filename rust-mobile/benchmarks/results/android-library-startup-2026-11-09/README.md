# Android library startup failure

Android startup previously called `expect` on `Library::open`. A malformed
`library.json`, unsupported index version, or inaccessible storage could thus
abort the reader before showing an error. Startup now opens a read-only error
view, identifies the library problem, and asks the reader to retain app data
and restart after storage is accessible. It does not create an empty substitute
library, repair, delete, or overwrite the existing index or books. Opening the
library can still create a missing `books` directory before encountering an
index error, as it did previously.

The existing `refuses_to_overwrite_corrupted_index` host test passed with
`cargo test --locked --offline -p reader-library refuses_to_overwrite_corrupted_index`.
An offline ARM64 normal-feature release library and separate Gradle debug APK
built successfully using Rust 1.97.1 and NDK 27.1.12297006. APK SHA-256 was
`0b290ee8c6a4c55e1200286ea36fe5324f889de99a2e7ecf38f63246d83a9cfc`,
matching the installed APK; `verify-android-apk.sh` passed. The source file
SHA-256 was `2c1b3059bdb7d7e5e3467e88c63f6fcbabe8ae799b1a4810b939b41868e1b093`.

One fresh Android 15 x86-64 emulator with ARM64 translation, private display,
dedicated ADB server, and audio disabled ran the APK. A real 1.5 GiB temporary
allocation succeeded before boot and 1 GiB after boot. A disposable app-private
index containing `malformed-index` and a synthetic book marker were created
before startup. The app remained running and displayed the
[error view](corrupt-index.png). The index SHA-256
`a296749533240caaf98d99fd7e4d1fff84c36dd356641216470ad2bf6b1c96fc`
and marker SHA-256
`f539b1b9fa7df22120e259a7ca808b664b0d378b964f79d7be1e5ac4cea7426f`
were unchanged after startup. The test did not exercise every I/O error or
recovery method, physical Android hardware, audio or narration. Only the
dedicated emulator, display, ADB server and disposable AVD data were stopped
and removed. No existing user library or pre-existing AVD was accessed.
