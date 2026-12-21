# Isolated host: in-flight draw and surface retirement

The experimental host's `AndroidWindow::draw` removes the renderer from the
mutex-protected window state while it draws, then returns it afterward. Before
this change, `retire_window_for_host` interpreted an absent renderer as a
successful retirement and cleared the stored native window. If retirement
were ever invoked concurrently with that draw, the caller could acknowledge
release while the in-flight renderer still owned its surface. The host is
intended to serialize commands and drawing on the render thread; this audit
does **not** establish that the interleaving actually occurs in that host.
`AndroidWindow` is nevertheless marked `Send` and `Sync`, and this method did
not enforce the assumed ownership condition.

The isolated prototype now returns an error if the renderer is absent instead
of acknowledging retirement. The native window reference is cleared only
after the renderer's retirement method returns successfully. The remembered
surface address is also cleared only on success: a future native window that
reuses the address will not be mistaken for the retired surface and needlessly
trigger full renderer recovery. Such address reuse has not been observed on a
device. The host's current
experimental failure policy may then abort the process, interrupting playback;
this is a fail-closed check, not a production-ready recovery strategy. It does
not fix unbounded `vkDeviceWaitIdle`, ignored driver errors, outstanding
presentation-engine use, or any other issue described in the
[wgpu teardown audit](../android-host60-wgpu-audit-2026-11-09/README.md).
Production Android remains unchanged.

Two standalone Rust tests pass. One coordinates two threads to reproduce the
same `Option` ownership transfer used by `draw`: while the renderer is held by
the simulated draw, retirement fails without invoking its closure or clearing
the address; after the renderer is returned, retirement succeeds and clears
the address. The other verifies that a GPU retirement error is propagated
without clearing it. These exercise the same helper called by
`retire_window_for_host`, but do not instantiate an Android window or GPU.
No emulator or physical device was used for this check.

From the repository root, with Rust 1.97.1:

```sh
rustc +1.97.1 --edition=2021 --test \
  rust-mobile/prototypes/android-host59/apps/android/vendor/gpui-mobile/src/android/host_renderer_gate.rs \
  -o /tmp/narrator-host61-retire-test
/tmp/narrator-host61-retire-test
```

At the time of this standalone test the helper SHA-256 was
`6613a9388ffc2acc678cc64b933dc0203b9325a0b245dce9ed2b9d0a89012f5a`,
`window.rs` was `0683f38476819cc386522f02024e51b20b562c0b0c2dc68dddab923ac9e88899`,
and `mod.rs` was `e866fb9e86165ab1f61b532a7d1d744208fad1f9f6f4a4319d6915b01754414c`.
An isolated ARM64 Android release build subsequently succeeded with a
[selected source manifest](../android-host61-enter-2026-11-09/source-before.sha256)
verified again after compilation. It is not a complete source snapshot, and
no Android lifecycle test specifically forces this retirement interleaving.
