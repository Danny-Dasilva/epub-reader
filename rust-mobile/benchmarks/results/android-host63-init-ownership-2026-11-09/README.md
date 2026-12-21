# Isolated Android host renderer-initialization ownership guard

The experimental process-lived host's `AndroidWindow::draw` temporarily takes
the renderer out of its mutex while drawing. Previously, a concurrent
`init_window` could interpret the missing renderer as a new-window state and
construct a second renderer even though the first still owned a live surface.
This possible interleaving is derived from the implementation; it has not been
observed on Android, and the host intends to serialize drawing and lifecycle
commands on its render thread.

The isolated prototype now tracks when `draw` has checked out the renderer.
`init_window` returns an error rather than creating or replacing a renderer in
that interval. It also rejects a missing renderer when a native-window or old
surface identity remains. Explicit checkout tracking is needed even after a
previous surface was retired, when both of those identities can be empty while
the retained renderer is still temporarily checked out. A genuinely headless
window remains eligible for first initialization.

Three standalone tests passed: an ownership-transfer test coordinates two
threads while the renderer is checked out, the initialization gate checks both
live-surface and retired-surface cases, and the existing failed-retirement
test remains passing. An offline `--locked` ARM64 release `cargo check` of the
isolated host prototype also passed. No APK was built for this change and no
Android device or emulator exercised the interleaving. The production host
was not modified. These checks do not establish safe wgpu/Vulkan presentation
retirement, prove the host cannot deadlock, or validate audio continuity.

At check time the prototype's `host_renderer_gate.rs` SHA-256 was
`53144be6e92e9e2d2262e98ab1dc42b4db6fa5eb0ad0650cb96e81d9c649a799`,
`window.rs` was
`1996a08660440b0c7fb3780e5a015baea26085a72af01b9a05d7febf741d903f`,
and its `Cargo.lock` was
`5e94bc770b8a9d9369d25af3a90f73d7acd22ec790ed577bd98d952717b273c4`.
These selected hashes are not a complete source snapshot. Reproduce the
standalone tests from the repository root:

```sh
rustc +1.97.1 --edition=2021 --test \
  rust-mobile/prototypes/android-host59/apps/android/vendor/gpui-mobile/src/android/host_renderer_gate.rs \
  -o /tmp/narrator-host63-renderer-gate-test
/tmp/narrator-host63-renderer-gate-test
```

See the [prior wgpu audit](../android-host60-wgpu-audit-2026-11-09/README.md)
for the unbounded Vulkan teardown and WSI limitations that remain.
