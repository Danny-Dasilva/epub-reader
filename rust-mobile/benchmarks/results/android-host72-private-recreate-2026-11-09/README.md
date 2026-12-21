# Private emulator state recreation attempt

A fresh API 35 x86-64 emulator was started with `-gpu swiftshader_indirect`,
private `ANDROID_AVD_HOME`, `ANDROID_USER_HOME`, `ANDROID_EMULATOR_HOME`,
`TMPDIR`, `XDG_CACHE_HOME` and `XDG_CONFIG_HOME`, and an absolute five-minute
boot deadline. A real 1.5 GiB preboot allocation succeeded. The emulator did
not finish booting, no postboot allocation occurred, and neither the prototype
APK nor its book was installed. The runner exited with `emulator did not
complete boot` and cleaned up its private emulator, ADB server, X display and
AVD. It provides no activity-recreation result.

The [emulator log](emulator.log) nevertheless reports the shared crash
database `/tmp/android-danny/emu-crash-37.2.13.db` and `Showing crashdialog to
get consent`; its annotations refer to the prior host-GPU crash. Thus the
private `TMPDIR` and XDG settings did not isolate that database. The dialog is
a possible explanation for the boot stall, but the evidence does not establish
causality. No shared crash report or database was modified or deleted by the
test runner. The private temporary files and runner are retained here.

`emulator -help-all` lists `-crash-report-mode disabled`, and the installed
binary contains the name `ANDROID_EMU_CRASH_REPORTING_DATABASE`. A future
separate attempt could verify whether these settings avoid the dialog and
isolate crash data before proceeding. Their behavior was not tested in this
run. Functional success in a software-rendered emulator would still not prove
physical-device GPU retirement or fix the production relaunch failure.
