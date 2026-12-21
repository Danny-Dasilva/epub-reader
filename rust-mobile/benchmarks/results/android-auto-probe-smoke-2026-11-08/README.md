# Android Auto probe functional smoke

On 2026-11-08, the normal debug APK (SHA-256
`70eea0ce03de365cfd71a3efab649bd1bf4ebda5b44a10a0c9e2ebaf25d33dce`)
was installed over the existing isolated Android 15 x86-64 emulator app with
ARM64 translation and audio disabled. The existing synthetic test book was
opened, Auto voice selected, and its final passage played to the visible
`Playback finished.` state. The emulator already had both voices and the
alignment model installed; no app data was cleared.

There was no `files/library/phonon-probe.json` before the run. After playback
finished and the delayed idle work ran, the app-private record was present
with `version: 2`, identities for the four Phonon and two alignment files,
and `rtf: 3.3887583286764706`. This verifies the deferred path can finish and
publish a full-workload record on this emulator. It is a single uncontrolled
run, not an Android-phone benchmark or proof of uninterrupted or audible
speech. The app's selection policy rejects this RTF when both voices are
available; this smoke did not independently observe which voice a subsequent
session selected. In-progress model loading and alignment remain non-preemptible.
