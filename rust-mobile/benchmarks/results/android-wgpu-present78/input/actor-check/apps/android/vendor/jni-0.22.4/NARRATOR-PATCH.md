# Android ARM64 ExceptionCheck ABI patch

This directory is the upstream `jni` 0.22.4 crate, distributed under the
upstream MIT or Apache-2.0 license (see the accompanying license files).
Only `src/env.rs` changes upstream behavior: on Android ARM64,
`Env::exception_check` calls the same JNI table entry using its JNI C return
type (`unsigned char` / `u8`) and converts it to Rust `bool` after the call.
All other targets retain upstream behavior. The upstream `src/env.rs` SHA-256
is `6998947f1f577ab800e6d9a7de58dc8e1fd5e5d2f416ec5be76478a8d4de6065`.

An optimized ARM64 NativeActivity control failed before `android_main` under
the Android 15 x86 emulator's ARM translation with upstream code (0/5 runs)
and reached it with this normalization (5/5 runs, same emulator boot). A
separate control verified the false, thrown, pending, and cleared exception
states under the patch. See `rust-mobile/benchmarks/jni-control/README.md`.
This experiment does not prove the underlying cause or behavior on physical
ARM devices. Other JNI methods returning boolean remain upstream behavior.
