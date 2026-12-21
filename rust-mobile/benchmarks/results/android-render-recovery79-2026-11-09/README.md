# Isolated renderer-process recovery feasibility

On 2026-11-09, one private API 35 x86-64 emulator using SwiftShader and disabled
audio ran a small **separate test app**. It is not the reader. Its exported test
Activity ran in `:renderer`; its synthetic foreground service ran in the app's
default process and wrote a heartbeat every 500 ms. The Activity drew a solid
surface once, then its test-only `surfaceDestroyed` deliberately waited on an
unreleased latch for one second and sent `SIGKILL` to its own renderer process.
That wait did not invoke Vulkan or touch the surface. The runner then started
a new Activity in a new renderer process.

The [log](logcat.txt) shows the timeout marker in renderer PID 2104, followed
by service PID 2307 continuing to emit heartbeats. The new Activity and its
surface appeared in renderer PID 3162. The runner verified the service PID
before and after renderer termination and after recreation; [result.txt](result.txt)
records all three PIDs. The installed test APK's SHA-256 matched the local
test APK; [hashes](hashes.txt), [selected input hashes recorded after the
run](selected-inputs-after.sha256), the [runner](../../../prototypes/android-host-actor63/experiments/render-process-recovery/run.py)
and [test source](../../../prototypes/android-host-actor63/experiments/render-process-recovery/gradle/app/src/main/)
are retained. Source hashes recorded after build do not establish a hermetic
build or prove the source bytes were unchanged during compilation. The runner
used a unique AVD, ADB server, display and private crash configuration,
performed real 1.5 GiB preboot and 1 GiB postboot allocations, then stopped
and removed only its private processes and AVD data. The [emulator log](emulator.log)
is retained.

This shows only that a deliberately killed, responsive renderer process did
not kill a separate synthetic service in this one emulator interleaving. It
does **not** test actual audio, the reader, wgpu, a stuck Vulkan call, a GPU
driver, device loss, Surface lifetime after a driver hang, a physical phone,
user force-stop, or service persistence on OEM systems. A process stuck in an
uninterruptible kernel call may not exit promptly; this test does not bound
that case. It does not prove that terminating a hung renderer meets Android's
surface callback contract or that process recreation restores app state.

Android's [SurfaceHolder callback contract](https://developer.android.com/reference/android/view/SurfaceHolder.Callback#surfaceDestroyed(android.view.SurfaceHolder))
requires rendering threads to stop accessing the Surface before its destroy
callback returns. The test kills the isolated process rather than returning
from that callback while a simulated retirement is unacknowledged. Whether a
real Vulkan/backend shutdown and Android window release would be safe under
all failure modes needs separate proof.

The actual reader's `NarratorPlaybackService.nativeClaim` and `nativeRun` use
the Rust process-local `JOBS` map in `apps/android/src/audio.rs`. Moving that
service or the reader to another process is **not** a manifest-only change:
book and job data, playback controls, sample/timing updates, lifecycle,
failure recovery, permissions, and privacy need a real bounded IPC design.
The current host, wgpu fork, and production app are unchanged. This feasibility
probe must not be shipped as the app.
