# Media3 Stop during pending registration

On a fresh Android 15 x86-64 emulator with ARM64 translation and disabled audio,
a private diagnostic APK forced a replacement speech job to pause immediately
before insertion into the actual Android ACTIVE registry. A test-only service
intent called the real Media3 `player.stop()`, and the log records entry into
`handleStop`. After release, job 3 reported `registered=false` and did not
enter `nativeRun`; a later Play created job 4 with `registered=true`, entered
`nativeRun`, and the media session reported PLAYING. See [markers](job-markers.txt),
[Stop log](diagnostic-log.txt), and [media session](media-session.txt).

The [private patch](private-instrumentation.patch) also holds completion of the
old service while the replacement is paused, ensuring the Media3 service remains
available to receive Stop. These deliberate test-only changes alter scheduling;
the result exercises this interleaving, not normal lifecycle ordering or old
service destruction. The diagnostic APK must not be shipped. Its SHA-256 was
`22304ab7471b9ecbc238482d508a12aced2b107da0e3d646f500503475c11836`.

The installed APK hash matched the built APK, and the repository verifier
checked bundled ONNX Runtime, eSpeak, font and license assets. All 386 staged
Leokani and eSpeak files matched the host [manifest](host-model.sha256); the
[guest manifest](guest-model.sha256) was captured after playback. The selected
private Android source files matched their prebuild hashes after the run;
shared dependencies were not comprehensively hashed. The synthetic fixture
and library hashes are in [hashes.txt](hashes.txt). The included [runner](run.py)
sets up the disposable AVD but the model staging and test interactions were
performed separately; it is not an automated one-command reproduction.

The test used a private ADB server, display and AVD. Those and the test's disk
reservations were removed afterward. This silent emulator run does not establish
acoustic quality, highlighting accuracy, physical-device timing, or Bluetooth
behavior.
