# Word-timing recovery accessibility

The unchanged normal APK `6cc17d27b25257635d0c6818d9008d164d1b6610569044471ec6aa379df1084b`
ran on a disposable Android 15 x86-64 emulator with ARM translation. A local
Sky fixture had no word-timing model, and emulator Wi-Fi and mobile data were
disabled before the app was opened.

In the stopped reader, UI Automator held the recovery button's accessibility
node while opening Settings; its attempted activation did not start a model
installation in this run. After Settings closed, the visible action started
the offline recovery attempt. The separate active-playback test also started
recovery from its warning. Both [stopped](baseline/test-result.txt) and
[playback](playback/test-result.txt) tests passed and crash buffers were empty.

The first direct test already passed: the bridge activates the normal click
handler without a separate explicit accessibility action. A speculative code
change was removed after the comparison; the restored APK has the original
hash. The run script initially treated those passing baseline tests as errors
because it expected a defect; it now treats the recorded passing output as a
pass. These checks do not validate a successful download, spoken TalkBack,
every stale-node race, or physical-device behavior.

Build the test with `ANDROID_HOME=/path/to/sdk bash build.sh /tmp/narrator-recovery-test3.jar`.
The offline emulator script uses the local SDK and models at the paths shown in
`run.py`; use `NARRATOR_RECOVERY_VARIANT=baseline` or `playback` with the
baseline APK staged at the path shown there.
