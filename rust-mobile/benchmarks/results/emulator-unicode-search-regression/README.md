# Search query length and navigation

The shared search engine and Android search panel use the same two UTF-16-unit minimum after trimming, so a supplementary character such as 🐈 is searchable. The shared search tests verify two emoji matches map to exact original UTF-8 byte ranges, reject a single-unit query even when lowercase expands it, and retain existing pagination and Unicode coverage. All ten reader-search tests passed.

The debug APK (SHA-256 `5636e2c45f4199cddd60da4d1cb47a5607cc82e7ded099b695b2e0cbba4f2b9f`) also ran the existing [search navigation test](../emulator-search-a11y/SearchResultsTest.java) on a silent Android 15 x86-64 emulator with ARM translation at 320 × 640 dp. The [result](test-result.txt) passed scrolling, paging, and opening an ordinary text result; the crash buffer was empty. Emoji entry via an Android keyboard and physical-device behavior were not tested.
