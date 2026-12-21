# Vulkan presentation-retirement capability probe

`probe.c` inventories the Vulkan loader, advertised instance extensions,
physical-device API versions, device extension names, and the
`swapchainMaintenance1` feature. It creates a Vulkan instance to enumerate
physical devices. It does **not** create a device, surface, swapchain, queue or
fence, draw or present anything, or modify app state. `maintenance1_feature=-1`
means the feature was not queried; it must not be interpreted as supported.
Even a reported extension and feature do not establish that a particular
Android surface supports presentation, that the dependencies are enabled in
the application's device, or that the driver correctly signals fences. The
probe reports the EXT name exposed by the pinned headers; it does not establish
support for a KHR-only implementation.

A separate [Android presentation-fence experiment](android-present/README.md)
creates an actual isolated surface and swapchain. Its scope and the limitations
of its SwiftShader run are recorded in the linked result report; it does not
change or validate the reader's wgpu backend.

Build an ARM64 Android executable using NDK r27b:

```sh
NDK=/path/to/android-sdk/ndk/27.1.12297006
"$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang" \
  -std=c11 -O2 -Wall -Wextra -Werror \
  rust-mobile/benchmarks/vulkan-retirement-probe/probe.c -ldl -o /tmp/vulkan-retirement-probe
```

Run it only on the explicitly selected disposable emulator or authorized test
device. Record the exact executable hash, device/OS, GPU/driver, full output and
exit status. This inventory alone cannot validate GPU teardown. No device or
emulator was used for the initial compilation.

## Why this matters for the isolated Android host

The pinned `wgpu-hal` 29.0.4 Vulkan implementation's
`vulkan/swapchain/native.rs` constructs `VkPresentInfoKHR` without a presentation
fence, and `release_resources` calls `vkDeviceWaitIdle`, ignores the result,
then destroys synchronization objects. A search of the pinned Vulkan backend
found no swapchain-maintenance or presentation-fence implementation. The
Android host's earlier `wgpu::Device::poll` timeout does not bound this later
driver call. A successful GPU queue wait alone does not prove that present
resources can safely be destroyed; the [Khronos guide](https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html)
describes this distinction.

Where the extension, its instance/device dependencies, and the feature are
available and enabled, `VK_EXT_swapchain_maintenance1` can attach a fence to
each present. The [Vulkan reference](https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainPresentFenceInfoKHR.html)
states that the swapchain may be destroyed after every associated prior present
fence has signaled. A signaled present fence is a resource-lifetime condition;
it does **not** necessarily mean the image has finished displaying. Its
[extension dependencies and promotion](https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_swapchain_maintenance1.html)
must be checked separately on each actual device. Some devices may lack it;
this project has no evidence of its availability on target phones.

This requires changes inside the backend or a carefully reviewed upstream
upgrade: query and enable the dependent extensions and feature, associate an
unsignaled fence with each present, track its lifetime across swapchain
generations and present error cases, quiesce new submissions, and wait for
the relevant fences before destroying their resources. The
[present specification](https://docs.vulkan.org/refpages/latest/refpages/source/vkQueuePresentKHR.html)
notes that some rejected presentations still enqueue queue operations, so an
error return cannot simply be treated as evidence that no work exists. A
finite fence wait can return timeout, and even its requested timeout may be
rounded up by an implementation. On timeout or device loss, the host still
needs an explicit policy that does not pretend a live surface is retired;
the existing prototype's process abort interrupts the audio service. Handling
acquired-but-unpresented images, cross-thread ownership, missing extension and
driver failures also requires design and validation. Android's
[`surfaceDestroyed`](https://developer.android.com/reference/android/view/SurfaceHolder.Callback#surfaceDestroyed(android.view.SurfaceHolder))
requires the drawing thread to stop touching the surface before return. A
backend fork and appropriate validation-layer plus physical-device tests are
needed; this probe neither supplies nor proves that implementation.

## Initial build and host smoke

On 2026-11-09 the source compiled as Android API 26 ARM64 with the command
above and `-Werror`. SHA-256: source
`f76c92cc1de7d71467924d3084d2e755a7431d5c65cd541d4c259a72bce63bbb`,
Android executable
`58c25ad095d393a98eb6229c0d3b7d114e6eaa63e8dd4e8a71b6debda98f4bd8`.
The pinned native Vulkan swapchain source SHA-256 was
`56a35a8604006d5fb092e4cf40e621032a91fe7ef6ca5091e4e0f8ef12d83193`.

The same C source also compiled and ran on this Linux host against its Vulkan
loader and reported one **llvmpipe software** physical device with the EXT
extension and feature advertised. That result only checks the inventory path
on that host; it says nothing about Android hardware, any real surface, the
Android app's enabled extensions, or successful fence behavior. A separate
[SwiftShader Android emulator inventory](../results/android-vulkan-retirement-probe-2026-11-09/README.md)
likewise does not establish any phone GPU's capabilities.
