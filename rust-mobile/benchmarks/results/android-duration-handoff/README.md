# Android listening estimate during Play and seek

The reader carries estimated audio lengths from the current book and voice into playback startup. The timeline reports that it is checking saved audio while the new session resolves cache readiness. Fresh inventory replaces the estimate's previous inputs when it arrives.

A disposable silent Android 15 emulator at 320 × 640 with 1.75× text exercised the 24-sentence Leokani fixture. The diagnostic APK delayed the first inventory check by three seconds. The slider reported 27 seconds on Play and 14 seconds after seeking to sentence 13, both during the checking state. The crash buffer was empty. The 11 pace tests and 82 timeline tests passed. [Test output](diagnostic/estimate-result.txt) · [Screenshot](diagnostic/estimate.png)

Builds and the emulator ran on the separate temporary filesystem. The first emulator attempt stopped before the test when the workspace filled and could not record a log. The successful run used temporary storage for its evidence as well. The historical web benchmark's generated dependencies and Next output were removed to reclaim disk space. Its source, lockfiles, model files and results were kept. [Build script](build-scratch.sh) · [Emulator runner](../android-cached-duration-estimate/run.py)

The standard ARM64 APK was built with the diagnostic delay disabled and passed the archive, signature, exact native-library and staged asset checks. The no-default-feature check passed. The verified APK is in the normal output location. The Moto was absent from ADB. [APK hash](default/apk.sha256) · [Asset check](default/assets-check.log)
