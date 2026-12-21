# Isolated actor host: resize while renderer is checked out

The actor63 prototype's `handle_resize` previously updated its cached native
window dimensions even when `draw` had temporarily taken the renderer out of
`WindowState`. In that interleaving it skipped the GPU resize, and a later
identical resize callback returned early because the cached dimensions already
matched. This follows from the code; it has not been reproduced on Android.
The process-lived host normally serializes operations on its render thread, so
this finding does not establish that the interleaving occurs in the running app.

The prototype now retains the latest pending dimensions under the state mutex.
The owner of a checked-out renderer applies pending sizes before putting it
back, with the final pending check and return performed under the same mutex.
Resizing the GPU drawable happens outside that mutex; the existing ownership
gate treats the renderer as checked out throughout. This change is confined to
`prototypes/android-host-actor63`, not production or host59.

Four standalone `host_renderer_gate.rs` tests passed, including a deterministic
two-thread pending-resize model. That test exercises the pending-size helper,
not the real window, wgpu or Android lifecycle. The actor63 app passed an offline
`cargo +1.97.1 check --locked --release --target aarch64-linux-android` using
NDK 27.1.12297006; it produced existing unused-code/import warnings. These
checks do not establish GPU/WSI teardown safety, device performance, or behavior
on physical Android hardware. GPU waits and surface retirement remain subject
to the limitations in the host60 audit. No Android runtime test was performed
for this change.

To run the helper tests from the repository root:

```sh
rustc +1.97.1 --edition=2021 --test \
  rust-mobile/prototypes/android-host-actor63/apps/android/vendor/gpui-mobile/src/android/host_renderer_gate.rs \
  -o /tmp/narrator-gpu64-resize-tests
/tmp/narrator-gpu64-resize-tests
```
