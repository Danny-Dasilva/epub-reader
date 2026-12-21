# Isolated Android host surface identity and wgpu teardown audit

The process-lived host in `prototypes/android-host59` is still experimental and
is not the production Android host. Its previous replacement decision compared
only the `ANativeWindow` pointer. If a later Activity or surface lifetime
receives the same pointer value, that could misclassify a replacement as a
resize and transfer the active token without retiring the previous lifetime.
Pointer reuse across the relevant Android callback sequence has **not** been
observed on a device; this is a possible ownership failure derived from the
code, not an emulator reproduction.

The isolated host now treats a surface as a resize only when its pointer,
Activity token and surface token all match the active lifetime. A different
token requires retirement even if the pointer is equal. If retirement fails
while replacing a surface, the prototype aborts rather than silently continuing
with the old surface. This failure policy can interrupt speech and the
foreground service; it is not a recommendation for production.

`host_lifecycle.rs` passed four standalone tests, including same-pointer/new
surface, same-pointer/new Activity, same-lifetime resize, and stale events. An
offline API 26 ARM64 release library compiled successfully from the isolated
prototype after the edit. The existing staged APK and JNI were **not** changed;
no emulator or physical-device run exercised this edit. Reproduce the pure
tests from the repository root:

```sh
rustc --edition=2021 --test \
  rust-mobile/prototypes/android-host59/apps/android/vendor/gpui-mobile/src/android/host_lifecycle.rs \
  -o /tmp/narrator-host60-surface-tests
/tmp/narrator-host60-surface-tests
```

## Pinned wgpu 29.0.4 Vulkan path

The local crate source inspected was under
`/home/danny/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`; [hashes](sources.sha256)
record the files. On the normal native Vulkan backend, when the last dispatch
reference is dropped, `wgpu-29.0.4/src/backend/wgpu_core.rs:3941` calls
`surface_drop`; `wgpu-core-29.0.4/src/instance.rs:1087` removes the surface
from its registry, and `instance.rs:664` unconfigures it when the core surface
is dropped. Vulkan `wgpu-hal-29.0.4/src/vulkan/instance.rs:1015` takes its
swapchain, calls `release_resources`, and then deletes the swapchain.
`vulkan/swapchain/native.rs:340` calls `vkDeviceWaitIdle`, ignores its returned
error, and then destroys swapchain-owned synchronization resources. The Vulkan
surface drop path calls `vkDestroySurfaceKHR` (`native.rs:38`). This call-chain
description assumes the relevant surface and swapchain are actually the last
live references and no competing use violates the API's synchronization rules.

The local pinned sources are [wgpu backend](</home/danny/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-29.0.4/src/backend/wgpu_core.rs:3941>),
[wgpu-core surface drop](</home/danny/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-core-29.0.4/src/instance.rs:664>),
[Vulkan unconfigure](</home/danny/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-hal-29.0.4/src/vulkan/instance.rs:1015>),
and [Vulkan swapchain release](</home/danny/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-hal-29.0.4/src/vulkan/swapchain/native.rs:340>).

The prototype's prior bounded `Device::poll` does not bound the subsequent
`vkDeviceWaitIdle` inside `drop`, and a successful return from the former does
not prove that subsequent submissions cannot occur. The host callback waits
two seconds for an acknowledgement; its current fail-stop policy can therefore
abort the process and service while a driver call is still in progress.
Furthermore, an ignored `vkDeviceWaitIdle` error is not a confirmed successful
retirement. The [Vulkan `vkDestroySwapchainKHR` specification](https://docs.vulkan.org/refpages/latest/refpages/source/vkDestroySwapchainKHR.html)
requires completion of operations using acquired images and describes image
memory as remaining in use until the presentation engine releases it; the
[surface destruction specification](https://docs.vulkan.org/refpages/latest/refpages/source/vkDestroySurfaceKHR.html)
requires associated swapchains to be destroyed first. These documents do not
establish that the prototype's callback and driver interactions are safe.

Real-device GPU/WSI behavior, concurrent queue submissions, old surface
references, callback ordering, IME/picker behavior and timeout handling remain
unverified. Do not adopt this prototype as the production host on this evidence.
