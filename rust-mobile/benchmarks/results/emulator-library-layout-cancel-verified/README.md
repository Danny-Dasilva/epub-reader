# Library cancellation and viewport resizing

On 2026-11-12 a disposable, silent Android 15 x86-64 emulator with ARM
translation ran the default APK (SHA-256
`4fab1cf26a3a66bf0f7f39ceb26863ceda0cf50a2092d7fd5b645bacc509f070`).
It used 100 synthetic parsed books with distinct staged covers.

After opening removal confirmation and scrolling to it, the controller
located the Cancel label in the [screen](confirmation-scrolled.png), tapped
it, and captured the [returned row](cancelled.png). The app-private
[library index](library-after-cancel.json) still contained 100 books,
including Sample Book 000. The [location record](cancel-location.txt) records
the exact image-template match and tap used for this run.

After scrolling farther down, the controller changed the emulator viewport
from 320 × 640 to 640 × 320 dp and back. The [wide screen](wide.png) kept the
two columns visible, and the [restored screen](restored.png) was byte-identical
to the [screen before resizing](before-resize.png). The sampled crash buffer
was empty; the private emulator and ADB server were stopped afterward.

Two earlier fixed-coordinate attempts did not establish cancellation: the
first tapped Remove on the disposable fixture, and the second opened a
cover. A retry also encountered an occupied local port before an emulator
started. This test changes viewport size with `wm size`; it is not a physical
rotation or activity-recreation test. It does not cover TalkBack, font scaling,
every row height, large-library performance or a physical phone.
