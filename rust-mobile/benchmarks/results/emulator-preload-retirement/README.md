# Experimental preloader retirement

At the time of this run, the `experimental-early-cache-start` feature added a bounded
preloader handoff but did not start cached audio early. A retirement
request is serialized with ticket selection, lets an already-selected ticket
finish, and prevents the worker from taking another ticket. The caller must
retain the handle until the worker exits; dropping it still cancels immediately.
If the pending Play request is cancelled, ordinary chapter preparation is
started again. The feature is disabled in the normal build.

The feature has since been extended to start an exact cached sentence before
acquiring the voice lock. See the [later emulator trace](../emulator-early-cache-start/README.md).

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation ran experimental diagnostic APK SHA-256
`1c1be2e3138f35949d4aa4bd955c456ff179cb88ec1e9d75f16c431fa74dd23c`,
using the [three-sentence synthetic book](book.json), local Sky/eSpeak and the
unsigned Android CTC model. Play was pressed during the second preload. The
[trace](events.log) shows retirement requested, the second sentence finishing
synthesis and alignment, retirement finishing after that sentence, cache hits
for sentences 1 and 2, and first audio submission. No third preload began in
the captured interval. This playback still waited for the second preload.

A separate [cancellation run](../emulator-preload-retirement-cancel/events.log)
pressed Cancel while the second sentence was in flight. The original synthesis
ended incomplete and a new preloader began preparing the second sentence;
no first-output marker appeared before the test stopped. Both sampled crash
buffers were empty. The private emulators and ADB servers were stopped.

Two retirement and three foreground-gate host tests passed. The experimental
Android build passed, and the normal APK was restored and passed staged-asset,
ZIP and v2 signature checks (SHA-256
`fbd2afa32252867b89ba05469f388c89209ba5e915865af60714d2410d3ee393`).
Neither build was installed on the Moto for this experiment. These checks do
not establish early playback, audible continuity, all cancellation or install
races, or physical-device performance.
