# Desktop reading typography and sentence playback

The desktop reader now retains EPUB heading levels, renders quotations with
italic text and a left rule, and embeds the same Crimson Pro reader and DM Sans
interface fonts as Android. If font registration fails, GPUI's platform fallback
remains available. Clicking a sentence starts playback, matching the original
reader; changing a chapter still stops playback. Search-result selection also
respects a sleep timer that expires during the selection.

The locked offline desktop suite passed 212 tests with 12 ignored, including
heading-level and sentence-range planning tests and the shared sleep/seek policy
checks. The development binary SHA-256 was
`41261dd66d3bb4763a1ad5ee4d1ef161c8d519cffd79eba89193a74a2708ea25`.
An Xvfb run opened the synthetic fixture from `../emulator-heading-levels/`.
The [before capture](before.png) shows the heading hierarchy, italic quote and
fonts. Clicking the smaller heading resulted in the [playing capture](selected.png):
the reader advanced to the following sentence, showed an active word and a
Pause control. The [earlier capture](selected-before-play-fix.png) shows the
same click only selecting text before the playback fix.

The Xvfb run used locally staged Leokani/eSpeak assets and an ALSA null sink.
It does not establish audible sound quality, timing accuracy, other platforms,
all interruption states, screen-reader speech or complete desktop parity.
