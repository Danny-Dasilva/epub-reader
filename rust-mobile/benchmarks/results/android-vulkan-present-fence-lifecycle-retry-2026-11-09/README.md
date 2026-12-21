# Android Vulkan present-fence experiment

An isolated test application ran in a private API 35 x86-64 emulator with
ARM64 translation and SwiftShader. It created three sequential Android
`SurfaceView` surfaces. For each, it created its own Vulkan instance, Android
surface, device and swapchain, enabled `VK_EXT_swapchain_maintenance1`, acquired
one image, submitted an image-layout transition, and called
`vkQueuePresentKHR` with a presentation fence. The [log](logcat.txt) records
three distinct Java surface identities. In each cycle both the submit fence and
the presentation fence signaled before the diagnostic destroyed its swapchain,
semaphores, fences, command pool, device and Vulkan surface. The first two
Android surfaces subsequently reported `surfaceDestroyed`. There was no draw
command or verification of pixels, and no `vkDeviceWaitIdle` call in this
success path.

The [Khronos reference](https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainPresentFenceInfoKHR.html)
describes what the presentation fence permits an application to destroy; it
does not promise that the image has finished displaying. This test does not use
the reader, GPUI, wgpu, a production render loop, validation layers, multiple
outstanding presents, concurrent surface destruction, an error return, a timed
out fence, or a hardware Android GPU. It does not establish that any physical
phone supports this extension, that a driver implements it correctly, that a
fence timeout is bounded by the OS, or that the replacement host is safe.
The test process deliberately calls `_exit` on any Vulkan failure rather than
attempting to retire possibly live resources. That fail-stop behavior would
interrupt the reader's playback service and is not a production policy.

The installed diagnostic APK matched SHA-256
`71ea72f35d0f953e22f5570354481f3ab77d26e57fd53066700d02c03a2df945`;
the packaged native library matched its staged file at
`23c2927788aeae03d14d18108b6dbc854bbc491f2b70ed904603365c93f28de6`.
The [source and artifact hashes](hashes.sha256) were collected after the
build; they are not a full dependency/toolchain provenance record. The run used
real 1.5 GiB preboot and 1 GiB postboot allocation checks, a private AVD and
ADB server, disabled emulator crash reporting, and cleaned its private
resources. [Device properties](device.txt), [emulator output](emulator.log),
[APK hash](apk.sha256), and the [runner](../../vulkan-retirement-probe/android-present/run-emulator.py)
are retained. The APK is a temporary diagnostic under `/tmp`, not a release.

Earlier attempts are retained separately: [the initial preboot reservation](../android-vulkan-present-fence-2026-11-09/failure.txt)
hit a disk quota before boot; [the lifecycle-marker preflight](../android-vulkan-present-fence-lifecycle-2026-11-09/failure.txt)
found a port in use before starting an emulator. An [earlier successful run](../android-vulkan-present-fence-retry-2026-11-09/logcat.txt)
recorded fence signals but did not log Android surface lifecycle identities.
