# Current Android word-timing recovery checks

The normal APK SHA-256 `8de55488bc14e8169ec0d82ab595f3bc94fedac5f33103a7b9af931a70675c70` was tested on separate disposable Android 15 x86-64 emulators with ARM translation. The synthetic Sky fixture included no word-timing model; Wi-Fi and mobile data were disabled before opening the app.

The [stopped test](baseline/test-result.txt) held the accessibility recovery node while Settings covered the reader; its attempted activation did not start an install in that sample. Once Settings closed, the visible recovery action started an offline install attempt. The separate [playback test](playback/test-result.txt) also started the offline attempt. Both crash buffers were empty. This confirms the bridge forwards these accessibility actions to the existing click handlers in the sampled states; no speculative duplicate handler was added.

These checks do not validate a successful network download, every stale-node race, spoken TalkBack, audible playback or physical-device behavior. The test and fixture are from [the earlier recovery investigation](../emulator-word-timing-recovery/README.md); `run.py` selects the current APK and uses the same test JAR built by the earlier directory's `build.sh`.
