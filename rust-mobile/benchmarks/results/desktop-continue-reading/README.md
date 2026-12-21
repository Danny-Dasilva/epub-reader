# Desktop Continue Reading

The library shows the most recently saved book, matching Android's selection rule. Open restores its saved sentence without starting audio; Resume restores it and starts playback. A missing progress preview can be backfilled from a bounded background read; larger or unsupported books may omit the preview. A recent cover can be retained in addition to the 64-book visible cover window, under the same 8 MiB encoded-thumbnail budget.

In an isolated Xvfb/AT-SPI run with a synthetic parsed book, Open selected sentence 11 and showed Play; Resume exposed Pause playback. The card showed the recovered chapter and 8% progress. The desktop suite passed 121 tests. This run used null audio and does not validate audible output, all recovery cases, narrow layouts or physical devices.
