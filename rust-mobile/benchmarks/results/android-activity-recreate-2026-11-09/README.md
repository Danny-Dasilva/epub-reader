# Android NativeActivity recreation investigation

On a fresh private Android 15 x86-64 emulator with ARM64 translation, private
Xvfb and disabled audio, debug APK SHA-256
`375eaef49209e27ddae9b19289bb4dcba4a31ed68f59e886e19608fdbe0809f4`
opened a synthetic saved book and started Phonon playback. The book and four
staged model files matched their host checksums before the test and in the
[post-run guest manifest](guest-after.sha256). A real 1.5 GiB temporary
allocation succeeded before boot and 1 GiB after boot.

The first trial started close to the end and finished before the lifecycle
action, so it did not test recreation. A second trial reset the disposable
library to the first sentence. While the playback service was in the
foreground in PID 4279, HOME left the activity **STOPPED** in the same process;
it did not establish destruction. The emulator-only developer setting
`settings put global always_finish_activities 1` had been set; no inference is
made about why the activity remained stopped.

The subsequent explicit test command was:

```sh
adb -s 127.0.0.1:5589 shell am start -f 0x10008000 \
  -n app.narrator.reader/dev.gpui.mobile.GpuiInputActivity
```

The flags request a new, cleared task. The app did not return to the reader;
the [launcher was visible](recreated.png). The same playback service remained
foreground in [PID 4279](service-after.txt). The [log](lifecycle-log.txt)
records the new launch and a native `must construct App on main thread` panic
on a new thread. A later ordinary `am start -n` also stayed on the
[launcher](normal-relaunch.png) and produced the same panic in that process.
The `GpuiPlatformView` class-load warning appears in the initial successful
launch as well, so its relationship to the failure is not established. The
explicit clear-task intent is the demonstrated trigger; ordinary background
and return, system-initiated activity recreation, and phone behavior were not
established by this test. The emulator had audio disabled, so service
foreground status does not establish audible continuity.

The pinned `gpui-mobile` revision's `src/android/host.rs` explicitly describes
this NativeActivity thread-lifetime failure and offers an additive
process-lived render-thread host. Its Java SurfaceView/input bridge is not
present in the checked-out example. Adopting that host requires preserving
activity, surface, input, IME, picker, lifecycle and playback service behavior;
the successful compilation or render of an isolated prototype would not by
itself establish those guarantees. Host file SHA-256:
`e53f372017b9bb0601fd240711ec8e728e145a2367ac59d7ae1bb9f4d8deaccc`.

The dedicated emulator and ADB server were stopped, the private Xvfb display
was stopped, and only this test's AVD and Android configuration were removed.
The emulator process exited with code 134 during shutdown; that shutdown result
is not evidence about app behavior. No physical device or pre-existing AVD was
used.
