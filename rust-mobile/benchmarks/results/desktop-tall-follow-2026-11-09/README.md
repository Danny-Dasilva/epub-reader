# Desktop follow within one tall paragraph

A Linux debug executable ran with a private Xvfb display, a 650×450 window,
the [synthetic parsed-book fixture](../android-follow-return-2026-11-09/fixture.json),
Phonon, and a private ALSA null sink. The fixture was copied into a disposable
library with saved progress on “Violet”. The alignment model was unavailable,
so the reader used sentence rather than word timing.

With auto-scroll enabled, the reader brought the saved “Violet” sentence's
[first line into view](violet.png) after Play. No input occurred after Play;
when playback advanced within the same paragraph, the view moved and the
following “White” sentence's [first line became visible](white.png). These are
sampled frames rather than a measurement of scroll smoothness. The null sink
discards audio, and this does not establish acoustic word accuracy, audible
transitions, physical-device performance, or behavior on other platforms.

In a second run with auto-scroll disabled, the reader started at [“Golden”](off-golden.png)
and progressed to [“Happy”](off-happy.png); the visible paragraph position
remained unchanged and the latter sentence continued below the viewport. No
scrolling input occurred during this captured interval.

The source and executable SHA-256 values were respectively
`dae87f5c587e3d786cdcf469934eac6775554f1e18e36cd7a8904ea0dde393e1` and
`ec90278b5ecc124ce964ca49d508fca0cbddaa09ddacb2d0b2477c50a504787a`.
The shared reading-follow source SHA-256 was
`fa3c8dbe4f4ca272c022e77969ef6db239badfd7cf6f6f60384e6362787f8553`;
the fixture SHA-256 was
`4a5afcb23b0aeb522dc71a5ff3c79606edcc1221b579b176a4933b094f680a68`.
An earlier attempt accidentally ran a stale binary; it is excluded from these
results. No existing user library was accessed or changed.
