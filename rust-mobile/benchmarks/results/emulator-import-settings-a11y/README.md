# Imported settings accessibility check

`ImportedSettingsTest.java` exercises the Android settings actions against a disposable library fixture containing imported sepia/24 text, follow-off/top and playback preferences. It checks that both actions expose enabled clickable nodes, that appearance exposes the Android Button role, that old nodes do not change preferences after the settings panel closes, and that freshly opened actions apply the imported settings, volume, speed and background playback. This is an accessibility-node test; it does not check spoken TalkBack or physical touch.

Build with:

```sh
ANDROID_HOME=/path/to/android-sdk bash rust-mobile/benchmarks/results/emulator-import-settings-a11y/build.sh /tmp/narrator-import-settings-a11y-complete.jar
python3 rust-mobile/benchmarks/results/emulator-import-settings-a11y/run.py
```

The test jar compiled with Android SDK 36. On 2026-11-13 the disposable Android 15 translated emulator installed the normal APK and fixture but ADB failed at the first library screenshot with exit 255. The test was not launched; no result is claimed. The harness stopped its private emulator, ADB server and display and removed the temporary AVD. The Moto was not present in ADB. The APK used SHA-256 `be020279bf6bc11661ec0b24ff699f880901b527561eb7ac145e06c734f9b0d5`.

The playback actions were added to the fixture and the updated jar compiled afterward; this updated test has not yet been run.

A subsequent isolated attempt set `VK_DRIVER_FILES` and `VK_ICD_FILENAMES` to the system `lvp_icd.json`; the emulator log confirmed selection of llvmpipe rather than NVIDIA Vulkan. ADB again failed with exit 255 at the first library screenshot before the test launched. This does not establish why the emulator disconnected or whether the app was functioning; no accessibility or playback result was obtained. The tested APK was `ad04a0f5f77a499edd9dd941ed3966e777c90d4726f5656b6e6db118e54d9bd5`.

The fixture and compiled test now also cover imported generation speed and word-timing preference. The expanded version has not yet run on Android.

A further disposable attempt increased emulator RAM and the data partition. After the APK and fixture were staged, the guest reported 4.9 GiB free on `/data`. While the emulator was running, a separate sandbox command reported `Quota exceeded` creating a temporary mount target. The test was interrupted during the initial wait before the screenshot, and its private emulator and AVD were removed. The quota error's cause was not established, and this attempt provides no UI result.

A larger-partition retry reached and captured the library screen, then sent the book-opening tap. Before the test launched, ADB failed with exit 255 on the reader screenshot. `/data` had reported 4.9 GiB free after staging, so the guest data partition was not full at that sampled point. The failure does not establish the later filesystem state, cause of the ADB disconnect, or an app test result.

Using a private AVD on the workspace filesystem instead of `/tmp` avoided the observed system-app filesystem failures in this sampled run. The first test run reached the actions but expected the follow-position control while follow was off; the control is intentionally hidden then. The corrected test re-enabled follow before checking its saved position. It passed in [workspace-avd-v2/test-result.txt](workspace-avd-v2/test-result.txt), exercising imported appearance, follow, volume, playback speed, background playback, generation speed and word timing, as well as stale-node actions. The crash buffer was empty. The run used a staged synthetic library and accessibility nodes, not the real file picker, spoken TalkBack, active playback or a physical device. The workspace AVD was removed after the run.
