# Experimental sentence tap and word follow

The default-off `benchmark-sentence-tap` prototype now retains the same
`StyledText` layout while painting highlight transitions, so measured word
following and explicit sentence reveal can use the layout associated with the
interactive text. Previously this prototype rebuilt its text layout and
compiled out both follow paths. The normal release feature set is unchanged.

Independent review identified an unresolved interaction: the animation's
parent element ID contains the highlight revision. A word transition between
touch-down and touch-up can therefore replace the child interactive state and
drop a tap; changing between animated and static branches can also change its
identity. One possible fix is to keep a stable animation parent and interactive
child while restarting animation through a separate revision token, without
scheduling continuous animation when idle or reduced motion is enabled. This
requires implementation and end-to-end touch testing. Keep the feature gated.

No APK was built, installed, or tested for this revision. In particular, the
prior prototype's emulator tap results do not establish that follow, reveal,
or taps during animation work together. Physical-device touch, accessibility,
performance, and audio remain unverified.

The gated Android path type-checked successfully with Rust 1.97.1:
`CARGO_TARGET_DIR=/tmp/narrator-guard29-target cargo +1.97.1 check --offline --profile benchmark --target aarch64-linux-android --features benchmark-sentence-tap -j 2`.
This check does not exercise runtime behavior.

## Stable identity candidate

The gated candidate now keeps the interactive text under a stable animation ID
while restarting its transition through a separate highlight-revision token.
A row-generation component changes that ID when reader blocks are rebuilt, so
an old touch state is not deliberately reused after a book or chapter change.
Disabled transitions request no ongoing animation frames. A pure restart-token
test passed, and the candidate type-checked for aarch64 Android with the
benchmark-sentence-tap feature. Neither check exercises actual GPUI touch-state
retention or cancellation: a touch-down, highlight update, touch-up sequence and
book/chapter replacement during a touch must still be tested on the runtime.
The feature remains off in normal builds; no new APK was built for this change.

## Raw Android touch caveat

Review of GPUI's portable recognizer found that a recognized touch tap emits
its synthetic mouse-down and mouse-up together at touch release. Therefore a
synthetic mouse-down/re-render/mouse-up test alone would not reproduce the
Android touch lifecycle. The text layout used for hit testing can change while
a finger is held, for example if automatic following scrolls the reader or a
chapter changes. The stable animation identity above does not establish that a
held touch cannot select a different sentence after such a change. Test real
raw touch down, trigger follow scrolling or replace rows, then release; cancel
or otherwise prevent stale targeting before considering promotion.

## Raw-touch retargeting review

The stable animation ID addresses the lifetime of GPUI's mouse-event state;
it does not establish that physical Android touch targets remain stable.
`Window::dispatch_touch_event` feeds raw touch through GPUI's recognizer.
Only after it recognizes a tap on touch release does it synchronously dispatch
the synthetic mouse down and up. `gestures.rs` assigns both synthetic positions
the release position. Consequently, `InteractiveText`'s existing down/up range
comparison does not compare the original touch-start target with the release
target. A within-slop drift across sentence boundaries, automatic scrolling,
or a reader-context change during a held finger could select the release
sentence rather than the one initially touched. This is a code-path risk, not
a reproduced emulator or device failure. Existing runtime tests do not cover it.

A possible reader-scoped guard is to expose an opt-in raw touch observer on
`InteractiveText` and capture the touch ID, original row-local text index,
text bounds, content mask, and row-generation identity at raw touch start.
For a recognized tap, the guard would allow selection only if the same touch
ends in the same sentence with unchanged row geometry and generation. A scoped
synthetic-touch ID is needed to associate the subsequent simulated mouse events
with that snapshot. The guard must not depend on redraw count, since highlight
animation redraws should not cancel a stationary touch. Hitbox IDs alone are
not stable across prepaint and are insufficient as a snapshot identity.

No such raw-touch API or guard has been implemented. A prototype would need
integration tests for same-sentence taps spanning highlight redraws, drift across
a sentence boundary, auto-scroll, book and chapter replacement, virtualized
row unmount/remount, touch cancellation, multiple touch IDs, occlusion, pans,
and claimed and unclaimed long presses. A raw start followed by a physical end
must be tested; synthetic mouse down/up injected across frames does not model
Android's actual event order. The feature remains disabled in normal builds.

## Raw-touch guard candidate

The default-off tap prototype now snapshots the physical touch ID, source
index, row bounds and clipping bounds at touch start. On a recognized touch
tap, it accepts a release only when the snapshot still belongs to the same
pointer, both indices are in the same sentence range, and the geometry matches.
The existing row-generation identity also changes on a block rebuild. Ordinary
mouse clicks and builds without `reader-tap-prototype` retain their previous
path. A second touch conservatively clears or replaces the first snapshot.

Three pure snapshot-policy tests passed, and isolated Android type-checks
passed with the tap feature and with the benchmark feature alone. These do not
exercise GPUI input dispatch. In particular, pan, long-press, cancellation,
occlusion, virtualized rows, multiple touches and scroll/reflow while holding
a finger need runtime tests. The prototype observes raw starts and cancels by
iterating the frame's mouse-listener registry; its overhead and side effects
have not been measured. Keep sentence tapping gated and do not infer physical
touch correctness from these checks.

## Instrumented emulator attempt

A separate debug APK with the gated tap prototype and touch diagnostics built
and passed asset verification (SHA-256
`8bebd3ff57768334ad25819b29f42c9ab9efdc62c6be67fb565547b081bb0c10`).
On the API 35 emulator it crashed during graphics startup with a SwiftShader
SPIR-V diagnostic and process exit 139, before any touch was injected. This
attempt provides no touch-guard result and does not isolate whether the APK
caused the emulator graphics failure. The emulator was restarted without
wiping; the original APK and a library/preferences backup were restored and
verified by matching hashes, including directory metadata. The synthetic
fixture was removed. The temporary candidate, backups and detailed test plan
remain under `/tmp/narrator-touch33-apk`, `/tmp/narrator-touch33-backup` and
`/tmp/narrator-overlay32/reader-touch-integration-plan.md`; these are local
scratch artifacts and may not persist.

A subsequent [raw-touch retry](../android-raw-touch-retry-2026-11-09/)
recorded one successful same-sentence tap on an API 35 emulator. Its held-touch
scroll attempt was canceled by Android before a guard decision and remains
inconclusive. See the retry report for restoration hashes and remaining cases.

A fresh disposable-emulator [diagnostic run](../android-touch-programmatic-scroll-2026-11-09/)
observed one guard rejection after an artificially triggered reader scroll
while the same raw touch was held. It does not test real auto-follow scrolling.

A subsequent [playback-follow test](../android-touch-playback-follow-2026-11-09/)
observed one explicit guard rejection after actual Leokani playback-driven
scrolling while the same raw touch was held. It used a translated emulator with
audio disabled and does not establish acoustic timing or physical-device
behavior. The tap feature remains disabled by default.
