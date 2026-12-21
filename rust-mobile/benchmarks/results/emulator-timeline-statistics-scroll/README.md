# Accessible chapter statistics scrolling

Expanded chapter statistics expose a named accessibility scroll view, with forward and backward actions, on compact and larger layouts. Individual statistics have labeled accessibility nodes with stable identities so changing counts do not change their identity.

The debug APK (SHA-256 `9e291fcbbf51062e5e267da535fcc3f407e100e2a389dcb13f71f1675cdd4108`) ran on disposable silent Android 15 x86-64 emulators with ARM translation. The [test](StatisticsScrollTest.java) expanded the statistics, found the labeled Passed row, scrolled forward and back, and checked its screen coordinates. It passed at [320 × 640 dp](test-result.txt) and [400 × 800 dp](../emulator-timeline-statistics-scroll-large/test-result.txt); both crash buffers were empty.

An initial test looked for the statistic as a text node and failed before the explicit labels were added. The first larger-layout setup tapped above the cover and never opened the reader; the corrected run passed. These checks exercise accessibility nodes and scrolling with playback stopped; they do not verify TalkBack, dynamically changing queue counts, acoustic output, or a physical device.
