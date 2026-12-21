# Isolated wgpu present-fence actor-host experiment

This experiment uses a **copied, diagnostic-only** actor host and the
experimental wgpu-hal 29.0.4 fork from `prototypes/android-host-actor63`.
It does not modify or replace the production host. The diagnostic copy forces
the Vulkan backend, adds bounded per-swapchain log markers, and, for the last
run only, queries the maintenance feature through the Vulkan core 1.1 entry
point when both the instance and physical-device API versions permit it.

The original fork compiled and packaged, but the first private API 35
SwiftShader emulator selected Vulkan and refused surface configuration with
`experimental present fences unavailable`. There was no presentation or
recreation in that run; [its log](evidence/logcat.txt) is retained. The
[second diagnostic](evidence2/logcat.txt) showed the instance and device
extension names present but the combined KHR feature query returned zero. The
[third diagnostic](evidence3/logcat.txt), on the same class of private
emulator, queried the feature separately: `vkGetPhysicalDeviceFeatures2KHR`
returned zero while the core `vkGetPhysicalDeviceFeatures2` returned one.
The reason for that entry-point discrepancy is not established; it is a
SwiftShader/Android-emulator observation, not a claim about phone drivers.

The final isolated candidate retained both query logs and used the separate
core result only after both Vulkan 1.1 version guards and the extension
prerequisite checks. On one fresh private API 35 x86-64 emulator with ARM64
translation, SwiftShader and audio disabled, [its log](evidence4/logcat.txt)
shows:

- Vulkan SwiftShader selected; a wgpu device and surface configured.
- The old swapchain attached presentation fences and, after forced Activity
  recreation, retired with two presentations and one pending fence. The
  existing `vkDeviceWaitIdle` returned successfully; the tracked present
  fence then signaled before the old surface was dropped.
- A new fenced presentation followed surface reattachment in the same app
  PID, 2290. [Before](evidence4/before.png) and [after](evidence4/after.png)
  screenshots show the synthetic empty reader UI. No playback service was
  started and audio was disabled.

This is one test-only happy path, **not a safe teardown design**. The fork
still waits unboundedly in `vkDeviceWaitIdle`, aborts the process on ambiguous
present/fence errors including `OUT_OF_DATE` and `SURFACE_LOST`, and does not
cover GL. It has no validation-layer, device-loss, concurrent-destroy,
acquired-but-unpresented-image, hardware-phone or active-audio-service
coverage. Neither a signaled present fence nor a screenshot establishes
audible continuity or physical display timing. The production NativeActivity
relaunch failure and the replacement host's safety remain unresolved.

The final diagnostic APK SHA-256 is
`f8ed01f4e31ebf64e032b95abe2a0e4ae54dfdd84dfaa84b16df95e424569289`;
the installed APK matched. The stripped Rust library SHA-256 is
`6dc31bc4f289f75adbfb605b51b5da2ceab477780784c53f99f07d00093da6cc`,
and the same bytes were found in the APK. The asset verifier passed. The
copied Rust source and manifests in [source4-before.sha256](source4-before.sha256)
matched after the release build and test; this is not a hermetic toolchain
or complete dependency provenance record. The exact test runner is
[run4.py](run4.py); it verifies the APK, uses its own AVD, ADB server, X display
and crash database, performs real 1.5 GiB preboot and 1 GiB postboot space
reservations, disables emulator audio and crash reporting, and cleans its own
resources. Earlier APKs, scripts, source deltas and logs remain in this
directory. The APK is diagnostic and must not be distributed as the app.

Storage cleanup: the experiment's generated Cargo `target` and the four Gradle
`app/build/intermediates` directories were removed after confirming no matching
process was running. The four APK outputs, source snapshots, scripts, logs and
screenshots remain; the final APK still has the SHA-256 above. Repeating a build
will regenerate the removed intermediates and requires the original toolchain
and dependencies. The current Android app's shared build target was retained.
