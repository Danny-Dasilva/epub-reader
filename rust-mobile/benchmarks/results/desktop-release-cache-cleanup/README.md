# Host release build storage cleanup

After confirming no Cargo, rustc or Gradle build was running, removed the host
`target/release/deps`, `target/release/build` and `target/release/.fingerprint`
directories, totaling approximately 1.7 GiB. These are regenerable build
intermediates; a future host release build will recreate them. Release
executables and the Android target were retained. `ldd` on each retained host
release executable showed no dependency on either removed directory.

The hashes of the desktop debug executable, Android release library, Android
debug APK and the retained `context-speak` executable were identical before
and after cleanup. The shared target measured 5.6 GiB afterward and
`rust-mobile` approximately 20 GiB. This check does not demonstrate a full
host release rebuild after cleanup.
