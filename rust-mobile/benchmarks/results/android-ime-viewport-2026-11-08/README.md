# Android IME viewport prototype

This is a diagnostic experiment, not a production keyboard fix. It requires the
`benchmark-ime-viewport` Rust feature, a debuggable APK, Android API 30 or later,
and launch extra `--ez narrator_test_ime_viewport true`. A normal build does not
include the inset update task or native JNI symbol; the Java entry point returns
without registering listeners unless the debug flag and launch extra are both
set. If the extra is supplied without the feature, the missing native symbol is
caught. Do not enable the feature in a shipping APK.

The debug-only listener sends the IME bottom inset in density-independent
pixels to a Rust atomic. A bounded coalescing channel wakes the GPUI task when
the inset changes, and the root's height is reduced by the latest inset. This
does not change the surface size or implement GPUI's viewport and insets
platform contracts. The inset model assumes a bottom-docked keyboard covering
the window.

On emulator-5580 (Android 15, 1080 x 1920 portrait, Gboard), opening the
keyboard moved the bottom bar above it (see `portrait.png`). Tapping its Open
button launched Android's document picker. After rotating to 1920 x 1080 with
the keyboard open, the bottom bar was absent from the visible area (see
`landscape.png`); reducing the root height alone is insufficient for the
existing layout at this size. Keyboard animation quality, keyboard dismissal,
split/floating keyboards, other system insets, accessibility, physical phones,
and frame pacing were not evaluated. This result does not establish playback
or alignment performance.

The original installed APK and staged native library were restored after the
test, and emulator rotation settings were restored. Rust Android `cargo check`
with the diagnostic feature and the debug Java compilation both passed.

## Adaptive landscape follow-up

An opt-in layout change hides the title and separate search toggle when an open
IME leaves less than 240 logical pixels in landscape. Find and Close appear
beside the input; the player bar is kept within the shortened root. On the same
emulator, the bar and search controls were visible (`landscape-adapted.png`),
and tapping Open launched the document picker. After returning from the picker,
tapping Close hid the keyboard but left the app confined to the shortened root,
with a blank area beneath (`landscape-dismissal-defect.png`). Thus this is not
ready to enable by default. Find, playback, animation smoothness, and physical
devices were not tested in this follow-up.

## Dismissal investigation

The instrumented picker-return reproduction established the ordering: Android
sent `apply visible=false bottom=0`, then a stale `progress visible=true
bottom=623`, then `end visible=false bottom=0`. The original code ignored the
end event, leaving the stale 623-pixel value as its last update. The prototype
now publishes the root insets at animation end when available; diagnostic logs
record apply, progress, and end events in `inset-events.log`.

On the same emulator, after the change the picker opened from the landscape
bar, and returning to the app restored the full landscape viewport
(`landscape-picker-return-fixed.png`). Direct Close restored the viewport as
well (`landscape-close-fixed.png`). Rotation from landscape to portrait with
the keyboard open showed the controls above the keyboard
(`portrait-rotation-fixed.png`), and Back restored the full portrait viewport
(`portrait-back-fixed.png`). These are single manual checks, not exhaustive
tests; no physical device, alternate keyboard, concurrent inset animations,
or automated animation smoothness measurements were used.

Production integration is feasible but needs more work: GPUI's Android backend
should publish consistent frame-snapshot insets and request a frame on change,
handle overlapping animations and lifecycle
changes, and maintain separate keyboard and system-bar geometry. Test Android
versions, density, split-screen, floating keyboards, accessibility and OEM
devices before enabling the feature. The current experiment remains opt-in.

## Event-driven follow-up

The 33 ms diagnostic polling loop was replaced with a capacity-one async
channel. JNI updates an atomic latest height and signals only on change; a
pending wake coalesces subsequent changes. This is application-level diagnostic
integration, not an implementation of GPUI's Android platform-inset APIs.

The optimized Android diagnostic build and debug APK build passed. On the same
emulator, portrait and landscape controls appeared above Gboard, rotation from
portrait to landscape retained the keyboard layout, Open launched the document
picker, and picker return, Back, and Close restored full landscape height. See
`event-portrait.png`, `event-landscape.png`, `event-picker-return.png`,
`event-back.png`, and `event-close.png`. These are manual checks at rest; they
do not establish animation smoothness, power savings, real-device behavior,
or correctness for overlapping and floating keyboard geometry.

## Focus and lifecycle follow-up

The diagnostic callback now tracks IME animations by identity, avoids
publishing target-state `onApplyWindowInsets` values while an IME animation is
active, and publishes the final root inset when the last tracked IME animation
ends. On window focus return it requests another inset dispatch. A plain-Java
test covers unrelated, duplicate, overlapping and unknown animation callbacks;
the Java test and debug APK build passed.

On the same emulator, Home and resume with the keyboard open kept the visible
layout (`lifecycle-resume.png`); opening and cancelling the document picker
restored full height (`lifecycle-picker.png`). After reopening the keyboard,
rotating to landscape retained visible controls (`lifecycle-landscape.png`),
and Back restored full height (`lifecycle-back.png`). The diagnostic event log
is `lifecycle-events.log`. These are single manual scenarios, not stress tests;
overlapping system animations were tested only in the standalone gate logic.

Production blockers remain: this is a process-global, single-reader diagnostic
bridge, not the Android GPUI backend's window-scoped visual-viewport and
safe-area contract; it supports the debug path only on API 30+, while the app
supports API 26; it treats the IME as a bottom inset and cannot describe a
floating keyboard or arbitrary occlusion; and callback cancellation, activity
recreation, concurrent animations, accessibility, alternate keyboards, OEMs,
real-device frame pacing and power usage require further validation. The code
remains feature- and intent-gated.

## Diagnostic overhead follow-up

Detailed event logging now additionally requires the debug intent extra
`--ez narrator_test_ime_trace true`. Each activity forwards its first logical
inset sample, then suppresses duplicates before crossing JNI; a new activity
therefore still sends its initial zero after recreation. The plain-Java test
covers initial zero, repeated values, changed values, dismissal and a new
instance. This reduces redundant diagnostic work but is not a power or frame
time measurement. The optimized diagnostic build and Android APK build passed.
On the Android 15 emulator, keyboard opening and Back dismissal reflowed in
portrait (`dedup-open.png`); the process emitted no inset log without the trace
extra and emitted an apply log with it.

In a separate manual check, after Back hid the keyboard, tapping the search
field did not reopen it (`dedup-retap-after-back.png`). The app now asks the
existing Android input proxy to show a hidden keyboard when an already-focused
search field is tapped. It does not reset the proxy, create a new session, or
restart input. Android 30+ skips this request while the keyboard is visible.

On the Android 15 emulator with Gboard, the normal build reopened the keyboard
after Back and retained an entered `wq` query (`reopen-preserve.png`). While the
keyboard was visible, tapping to move the caret and typing inserted at the new
position (`reopen-caret.png`). Find and Close dismissed the keyboard; no book
was open for the Find test. The opt-in viewport build also reopened and
reflowed (`reopen-optin.png`). These manual checks do not establish behavior
for selection ranges, multi-stage composition, older Android, alternate IMEs,
or physical devices. The viewport experiment remains opt-in.

The normal Close search path now blurs the GPUI window before hiding the IME,
matching the compact Close and Find paths. On the Android 15/API 35 emulator,
Close hid the keyboard and reopening search then tapping the field showed it
again (`close-blur.png`, `close-blur-reopen.png`). Both available emulators
were API 35 and the installed SDK had no older image, so this is not evidence
for Android API 26–29. The original APK and staged JNI library were restored.
