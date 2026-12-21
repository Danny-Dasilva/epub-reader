# Desktop chapter preparation totals

`check.py` opens a disposable two-chapter library in the desktop reader under
Xvfb, using Leokani and an ALSA null sink. Through AT-SPI it checks the initial
zero total, starts playback, waits for the second chapter and the explicit
`Playback finished.` status, checks that chapter's generated total is one,
and navigates back to verify the prior session total is cleared.

The final run passed. The AT-SPI daemon emitted unknown-signature warnings, and
the desktop portal warned when the isolated bus shut down. An initial run
failed because a virtualized node disappeared while the harness read it; the
harness now tolerates that. A second run reached the expected stopped chapter
but could not see a completion status because the status had no accessibility
node. The reader now exposes that status and the final run checks it directly.

This does not check live intermediate queue counts, screen-reader
announcements, audible output, other output backends or physical devices.

With `NARRATOR_TEST_SCREENSHOT` set, the same test also captures the finished
reader. The [1024×768 capture](layout-1024.png) shows the grouped playback
controls, separated sentence and chapter controls, and a muted unavailable
next chapter. With `NARRATOR_TEST_WIDTH=600`, the test resizes the window to
600×700, checks that reader options open and close, and arms, reveals and
cancels a sleep timer through those options. The [600-pixel capture](layout-600.png)
shows the collapsed state. Other window sizes, long labels, keyboard focus and
other themes remain unverified.
