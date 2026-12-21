# Normal Android build after the Stop diagnostic

The non-instrumented `apps/android` ARM64 release library was rebuilt into
`target-android-current48`, and a separate debug APK was packaged at
`rust-mobile/target-production-stop63/app-debug.apk`. No staged JNI library or
existing APK was overwritten. [Artifact hashes](artifacts.sha256) identify both.

Cargo initially reported the normal package as fresh even though a private
diagnostic package had overwritten the shared output path. Touching the normal
source file forced Cargo to compile the normal package; the content of every
selected source was unchanged. The APK's narrator library is byte-identical
to the rebuilt target library. Every DEX and native library in the APK was
scanned for the known diagnostic markers (`audio63-*`,
`AUDIO63_DIAGNOSTIC_STOP`, and `Audio63Diagnostic`); none were present. The
[JNI exports](jni-exports.txt) are recorded for review. This marker scan is
specific to the private diagnostic, not a general proof that no debug behavior
exists.

The APK passed `verify-android-apk.sh`, including ONNX Runtime, eSpeak data,
the embedded Arabic font, and its license. The 450 selected Android, Gradle,
vendored, shared-crate and build-manifest files in [before](source-before.sha256)
and [after](source-after.sha256) match exactly. This selection does not include
the toolchain, all external Cargo/Gradle dependencies, or every build input, so
it is not a fully reproducible build attestation. No device installation or
runtime test was performed for this rebuilt APK.
