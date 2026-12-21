# Android snapshot build storage

On 2026-11-11, `rust-mobile` used approximately 45 GiB. Thirteen retired `rust-mobile/apps/android-ui*/gradle/app/build/intermediates` directories used 3.8 GiB according to `du`. No emulator or build using these snapshots was running. Their generated intermediates were removed; source, Gradle outputs and the current Android Cargo and offline Gradle caches were retained. All 13 remaining snapshot debug APKs passed `unzip -tq` afterward.

Filesystem available space increased from 18,864,623,616 bytes to 22,858,256,384 bytes, approximately 3.72 GiB. Other processes can change free space concurrently, so the difference is not a precise per-file measurement. The recorded 45 GiB is for `rust-mobile`, not the whole repository. Rebuilding an old snapshot will regenerate its intermediates.

A second cleanup removed approximately 3.6 GiB of generated Gradle intermediates from 13 additional retired `target-*` snapshots and `apps/android-validate104`. Their sources and APK outputs were kept; all 13 retained APKs passed ZIP integrity checks. Available filesystem space rose from 13,798,019,072 to 17,600,139,264 bytes, subject to concurrent filesystem changes. The separate `.claude` worktree was left intact.

A further cleanup removed 951 rebuildable `.rlib` and `.rmeta` dependency files (1.09 GiB by file size) from the retired `android-binder86-voices`, `android-binder87-combined` and `android-binder88-stream` prototype target directories. Sources, APKs, executables and the active Android target were retained. All three retained APKs passed ZIP integrity checks. Filesystem availability rose from 13,608,087,552 to 14,774,042,624 bytes; concurrent filesystem activity can affect that measurement. Rebuilding those prototypes will regenerate the removed dependencies.

The same cleanup removed 321 dependency archives (0.36 GiB by file size) from the retired `android-binder90-snapshot` target. Its APK passed ZIP integrity checking; sources and executable outputs were kept. Available space changed from 12,882,874,368 to 13,269,700,608 bytes during the cleanup.
