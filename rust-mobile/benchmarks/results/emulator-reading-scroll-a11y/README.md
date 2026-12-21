# Accessible book scrolling

On 2026-11-12 a disposable Android 15 x86-64 emulator with ARM translation and
a 320 × 640 viewport ran experimental accessibility APK SHA-256
`56f184cc7a82612cd326a81b62db2ddcd96dc57c78b1efe444a00ed9a6ba358b`.
The synthetic parsed [book](book.json) contains ten paragraphs. The
[UI Automator test](ReadingScrollTest.java) found the Books and Search header
actions clickable, used Android's forward scroll action on the book text,
observed the third paragraph within the viewport, then scrolled backward and
observed the first paragraph at its original position. See the
[test output](test-result.txt). The sampled crash buffer was empty.

The source also suspends follow and cancels a pending automatic reveal when an
accessibility scroll is accepted; this idle test did not exercise playback or
those transitions. It used the opt-in accessibility bridge, which remains
disabled in the normal build. Spoken TalkBack, focus traversal, long paragraphs,
chapter boundaries, accessibility scroll during playback, lifecycle safety
and physical devices remain unverified. The private emulator and ADB server
were stopped afterward.
