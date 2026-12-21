# Experimental chapter-boundary admission

The opt-in chapter fence now serializes its release/admission decision with
sleep-timer edits under the existing timer mutex. If a chapter timer is rearmed
before admission, the output path re-enters the hold. If next-chapter output
has already been admitted, a new timer for the previous chapter is rejected
with an explanatory message instead of claiming that the boundary can still be
held. A per-job set retains crossed chapters while output can be ahead of the
reader. The existing bounded fallback remains for stalled or unavailable
platform state; in that case exact stopping is still not guaranteed.

An audio-disabled Android 35 x86-64 emulator with ARM translation, 720 × 1604
and 280 dpi ran experimental APK SHA-256
`83612d63f5902f1d04e9be0ea4ecaf9d87bb76cd840b5b2230580b38b29fbc51`
with the synthetic [fixture](../emulator-default-chapter-timer/fixture.epub)
and local Leokani/eSpeak assets. An early Chapter timer [paused at the end of
chapter one](early-boundary.png). Rearming while paused was logged as a new
boundary expiry ([log](rearmed-log.txt)); the subsequent Resume proceeded to
[chapter two](rearmed-boundary.png). This is a single run, and the second timer
expired while the app was already paused at that boundary.

A first late-arm attempt was inconclusive because the UI had already advanced
to chapter two. In a second attempt, the timer selection was triggered by the
next-chapter Begin log while the settings sheet still showed [chapter one and
the timer off](late2-settings.png). After closing the sheet, the app displayed
[the late-arm message](late2-result.png). This checks the visible rejection in
one run; it does not force the exact interval between a hold release and an
admission decision. The [late log](late-log.txt) contains the observed Begin.

Fourteen host gate tests cover the admission ordering model and earlier gate
invariants. Both normal and experimental Android configurations passed target
checks, and the experimental APK built. Normal local APK and native artifacts
were restored; the experimental build was not installed on the Moto. Audible
boundary accuracy, repeated concurrent edit races, late-arm behavior beyond
rejection, failure/fallback paths, lifecycle, route changes and device behavior
remain unverified. The fence stays disabled by default and the normal app's
chapter-end overshoot remains a parity gap.
