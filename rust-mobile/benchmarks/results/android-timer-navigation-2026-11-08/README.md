# Sleep timer chapter-navigation smoke

On 2026-11-08, the normal debug APK (SHA-256
`7d230570d3e68722404de3a0f01731de807294c72de06b24fd0fef446f5f7abc`)
ran on an Android 15 x86-64 emulator with ARM64 translation and audio disabled.
Using an existing synthetic test book and Leokani, playback was started in
chapter 2 and the 15-minute timer was armed ([before.png](before.png)). Tapping
next chapter stopped playback in chapter 3, retained the 15-minute timer, and
showed the instruction to press Play ([after.png](after.png)). This does not
measure exact remaining time, the ultimate cutoff, audible output, or behavior
on a physical device.

The new search-result handler shares the same stopped-navigation function, but
the search-result flow was not successfully exercised in this run: injected
text did not appear in the emulator field. The existing timer unit tests cover
the underlying epoch handoff and chapter deadlines, not this UI interaction.
