# Settings header and Back check

An audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi was used to
check the settings sheet. The header and Close control remained visible after
[scrolling to the lower settings](scrolled.png), and tapping Close dismissed
the sheet ([result](closed.png)).

With the subsequent Escape handler build, Android Back closed the visibly
[open sheet](back-open.png) and returned to the [library](back-after.png).
Another Back on the empty library left it on that screen; this is not evidence
of complete Android Back navigation. The handler only consumes Escape when the
sheet is open. The test did not cover a book, IME, other overlays, predictive
Back, accessibility, audio, or physical-device interaction.

The experimental Sky APK SHA-256
`304311606fb0b5326ecdf46e759bb88f97832a08d4078e7bf956556f855711d3`
passed the Android build, archive check and v2 signature check and was installed
on the dozing Moto without clearing data or launching the app.
