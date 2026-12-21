# Preloader recovery after an Android memory trim

An automatic cache trim previously called the same scheduler replan used for
a user selection. That reset failed-sentence state, causing the preloader to
retry unrelated failures while rebuilding the cache. Automatic trim recovery
now keeps failed sentences unavailable and schedules lost retained audio;
explicit selection/replanning can still request a retry.

The 56-test [host suite](host-tests.log) covers failed focus and later failed
sentences, regeneration after trim, explicit retry, and 20,000 randomized
schedule operations. A diagnostic APK with a 256 KiB metadata cache
(`08c6785e9b5ffa16015b63ed8c58b5714080ecc672bdbd76b0e6d90c012173e6`)
ran on a disposable Android 15 x86-64 emulator with ARM translation. Its
[initial log](diagnostic/initial.log) shows retained, unavailable, retained
outcomes for a three-sentence book whose middle sentence exceeds the
preloader's token limit. After `am send-trim-memory ... RUNNING_LOW`, the
[trim log](diagnostic/trim.log) shows the native trim callback, recovery with
one unavailable sentence, and fresh retained outcomes for sentences 1 and 3;
no second attempt for sentence 2 appeared in the observed window. The
[reader](diagnostic/after-trim.png) displayed two retained and one not
prepared. A subsequent [accessibility selection](diagnostic/selection-result.txt)
moved to the failed sentence and the [new log](diagnostic/selection.log)
showed that the preloader attempted it again. It remained unavailable because
the fixture still exceeds the limit. The sampled crash buffer was empty. The first attempted fixture
used Chinese text that the current frontend actually retained, so that run
was stopped and replaced by the over-limit fixture.

The restored normal APK `db759210a6e10f39fc83186d9a603d684a3e71e14c1769cac096622d51d5855a`
passed asset and v2 signature checks and a separate silent [live queue and
seek regression](normal/test-result.txt), with an empty crash buffer. The
diagnostic run did not test audible playback, natural sentence transitions,
all trim races, or physical Android behavior. The Moto was not connected.

`run.py` uses the local SDK, diagnostic APK and selection-test JAR at the paths
shown in the script. Build the selection JAR with `ANDROID_HOME=/path/to/sdk
bash build-selection.sh /tmp/narrator-trim-selection-test.jar`. The normal-build
test uses `normal/run.py` and the local UI Automator test JAR referenced there.
Both use disposable emulator data.
