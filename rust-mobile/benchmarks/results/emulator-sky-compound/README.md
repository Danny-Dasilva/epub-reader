# Sky compound-word highlighting

Sky's transcript mapper now accepts ordinary hyphenated words when the frontend verifies both the isolated compound and the full sentence. Its spoken parts share the displayed compound's source range and merge into one highlight. Acronym-like parts, isolated letter names, unsupported forms and sentences long enough to split through the compound still fall back to sentence highlighting.

Host eSpeak accepted the sampled compounds `well-known`, `long-term`, `mother-in-law` and `blue-green`, and rejected `X-ray`. A host Sky and CTC run for `A well-known path.` returned one 0.420–0.860 second interval for the `well-known` source range. The 28 focused Sky tests passed, including pronunciation mismatch and long-sentence rejection.

A silent Android 15 emulator with ARM translation ran the standard APK `ea42b9ff2acb66cfae625dbb213a0735beb1a83e65d45f522c75ef980a3b7d13`, Sky and the timing model. Frames sampled from the playback recording show the highlight on [the preceding word](before-compound.png), [the complete compound](compound.png), and [the following word](after-compound.png). The crash buffer was empty. The APK passed staged asset, ZIP and signature checks.

These model estimates and silent screenshots do not establish acoustic boundary accuracy, audible continuity or physical-device behavior. The emulator and private ADB server were stopped after the run.
