# Terminal prefetch error cleanup

When the shared prefetch stage receives a queued error, it now fences further
producer admission and reports any later accepted sentences as discarded before
forwarding the error. This keeps queue bookkeeping from retaining entries whose
audio was dropped. The current normal Android producer generally stops after
queuing an error; this change protects the stage's error contract and does not
claim that the tested ordering was observed in ordinary playback.

A deterministic host test places a sentence after an error. The previous path
[failed](baseline-test.txt) to report that sentence as discarded; the updated
stage passes that test and a disk-spool variant that also checks space is
released. All 23 prefetch/spool host tests passed. The Android release build
and no-default-feature check passed; the desktop suite passed 213 tests with
12 ignored. The normal APK passed staged-asset and v2 signature checks,
SHA-256 `156c9eeb01b56818daf9c411d1da048fa36ff6d5bffdc7a468faee1b53a73261`.

A separate silent Android emulator run on the normal APK passed live
preparation, queue-statistics, seek and post-seek progression checks; see
[the result](../emulator-queue-error-regression/test-result.txt). Its crash
buffer was empty. That run did not inject a synthesis error, so it is a normal
playback regression check rather than an end-to-end error-path validation. It
does not establish sound quality, acoustic timing or Moto performance.

A subsequent [normal-APK emulator test](../emulator-synthesis-error/README.md)
exercised a real unpronounceable sentence after earlier speech and continued
after skipping it. It did not queue later work behind the terminal error.
