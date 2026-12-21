# Isolated Android presentation-fence test

This is a standalone throwaway diagnostic, not the reader or a wgpu patch.
It presents one layout-transitioned swapchain image for each of three
sequential SurfaceViews, attaches an EXT presentation fence, waits for both
the submission and presentation fences, and destroys those Vulkan objects.
There is no drawing or pixel verification. Vulkan errors and fence timeouts
terminate this isolated process without destroying potentially live resources;
that policy is not suitable for the reader's playback service. Its success
does not validate overlapping surface callbacks, multiple queued presents,
GPU loss or physical devices. The independent host-XCB build mode in
`present.c` has not been run as part of this Android result.

The NDK r27b ARM64 build used:

```sh
NDK=/path/to/android-sdk/ndk/27.1.12297006
"$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang" \
  -std=c11 -O2 -Wall -Wextra -Werror -shared -fPIC present.c \
  -lvulkan -landroid -llog -o app/src/main/jniLibs/arm64-v8a/libvkretire.so
```

Build a debug APK offline with Gradle 9.4.1 and Android Gradle plugin 9.1.0,
then adapt `run-emulator.py` to point at that APK and a new result directory.
It requires a private emulator, unused ADB ports and real storage reservations;
it does not touch an existing app or AVD. Its five-second Vulkan waits are
requested timeouts, not a guarantee that an unresponsive driver returns within
that wall time. See the [Android test report](../../results/android-vulkan-present-fence-lifecycle-retry-2026-11-09/README.md)
for the exact tested APK hash and scope.
