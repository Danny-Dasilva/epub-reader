# Android Vulkan retirement capability inventory

On 2026-11-09 a new private API 35 x86-64 emulator with ARM64 translation ran
the read-only [Vulkan probe](../../vulkan-retirement-probe/README.md). It used
SwiftShader software rendering, not a phone GPU. The host and guest executable
SHA-256 matched `58c25ad095d393a98eb6229c0d3b7d114e6eaa63e8dd4e8a71b6debda98f4bd8`;
the app was not installed or modified. The guest reported Vulkan instance API
1.3.0, the instance surface and surface-maintenance dependencies, and one
SwiftShader physical device advertising `VK_KHR_swapchain`,
`VK_EXT_swapchain_maintenance1`, and the extension feature as true. The
[raw output](probe.stdout), [exit status](probe.exit), [binary hash](probe.sha256),
[emulator log](emulator.log) and disposable guest [system properties](device.txt)
are retained.

This is a **capability inventory**, not a present-fence test. The probe creates
no VkDevice, Android surface, swapchain or fence and does not enable the
extension in wgpu. It cannot establish feature correctness, Android lifecycle
safety, GPU retirement, physical-phone availability or performance. An
advertised device extension plus feature alone is insufficient: the required
instance extensions and the actual application's selected device, features
and queue must be checked before using it. See the [probe notes](../../vulkan-retirement-probe/README.md)
for the primary specifications and backend changes that would be required.

The [runner](../../vulkan-retirement-probe/run-emulator.py) used its own AVD,
ADB server and emulator ports, a private crash-database path and disabled crash
reporting. It verified real 1.5 GiB preboot and 1 GiB postboot allocations,
verified the pushed executable hash, then stopped its private emulator and ADB
server and removed its private AVD. Existing devices, AVDs and crash reports
were not targeted. The temporary ARM64 executable is not a distribution
artifact and may not persist.
