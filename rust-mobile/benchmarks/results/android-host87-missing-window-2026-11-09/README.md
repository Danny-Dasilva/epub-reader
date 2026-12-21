# Tracked-surface retirement without a GPUI window

The isolated actor-host source previously cleared its tracked surface and
acknowledged retirement when `platform.primary_window()` returned `None`,
without calling a renderer retirement operation. Likewise, a replacement
surface could proceed after the same missing-window condition. This is a
source-derived ownership gap; no Android run has reproduced it.

The prototype now rejects retirement without the tracked GPUI window. A
replacement fails the existing experimental fail-stop path, and destruction
returns a negative acknowledgment without clearing the surface identity. A
same-surface resize with a missing window also follows fail-stop instead of
silently returning. The missing-window check deliberately does not infer that
the underlying Vulkan presentation engine has retired anything.

Five standalone helper tests passed, including the missing-window callback,
retirement-error propagation, and a concurrent checked-out renderer. The host
source also parsed with the locally installed `rustfmt`. This is not a full
Android compilation, integration test, device test, or evidence that the
missing-window interleaving actually occurs. The prototype still aborts its
whole process on certain failures; because playback currently shares that
process, this remains unsuitable for production. GPU retirement, unbounded
driver calls, input ordering and actual service isolation remain open.

Reproduce the helper tests with a writable temporary location:

```sh
rustc +1.97.1 --edition=2021 --test \
  rust-mobile/prototypes/android-host-actor63/apps/android/vendor/gpui-mobile/src/android/host_renderer_gate.rs \
  -o /path/to/writable/host-renderer-gate-test
/path/to/writable/host-renderer-gate-test
```
