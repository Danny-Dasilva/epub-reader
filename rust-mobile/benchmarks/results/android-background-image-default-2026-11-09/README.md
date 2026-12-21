# Default Android background image worker: visual smoke

The Android debug APK with SHA-256 `0ec2d3c9f429b1e7823ed5674a1f3f9e1e534d3630e173cc06f9cef041a3f46e` was installed on emulator-5580. The emulator was restarted without wiping its existing AVD and used SwiftShader software rendering. A [synthetic EPUB](fixture.epub), SHA-256 `519341a43d3185d78b0e2aa910bda21ab2d68ffd0c846a3ee9009bd39f818759`, contains the same red PNG as both a base64 data URL and a relative archive file.

The [inline screenshot](inline.png) shows the first PNG beneath its label. After scrolling twice within the reading area, the [archive screenshot](archive.png) shows the second red PNG beneath “Archived image follows.” Both are small synthetic images; this checks rendering with the default worker, not image latency, scrolling smoothness, memory usage, failed-image layout, supersession during navigation or physical-phone behavior.

The emulator library JSON, book listing and preferences XML were backed up before inserting the test book and verified byte-for-byte after restoration. The injected EPUB and temporary device files were removed and the app relaunched.
