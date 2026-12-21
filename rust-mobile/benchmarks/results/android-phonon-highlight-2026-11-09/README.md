# Phonon highlight visual sample on a disposable emulator

A uniquely created API 35 x86-64 Android emulator with ARM64 translation,
software host graphics and disabled audio ran the normal-feature debug APK
SHA-256 `60929a43096b9f7deee1866a5a2ec15d921aadae1957414177b45064ce7472b7`.
The app's asset verifier passed before installation. No previous AVD, its data,
or recovery backups were accessed. The synthetic
[EPUB](../android-word-follow-2026-11-09/fixture.epub) SHA-256 was
`bf678dd29bcd1878a74038595d7b56ff65f884c1a1008129c4d5afa8c20e7770`.
The disposable app's [voice preference](settings.xml) was explicitly Phonon;
no Leokani model was staged.

The test opened the synthetic book, selected Play, and captured 100 screenshots
at approximately 0.7-second intervals plus capture/ADB overhead. Two samples
show active highlights on [“lanterns”](highlight-lanterns.png) and
[“Happy”](highlight-happy.png) while the reader was playing. This establishes
that visible Phonon highlighting occurred in those samples; it does not verify
word boundaries against speech, animation smoothness, audio quality, playback
latency, physical-device behavior, or the timing of every word. Emulator audio
was disabled, and no acoustic audio was captured.

The locally provisioned Phonon q8 model and the installer-equivalent unsigned
CTC model, stored under the app's `model_int8.onnx` name, were verified on the
disposable emulator after staging, immediately before playback, and after the
app was force-stopped. Their SHA-256 values respectively matched the host files
at all checks:

- Phonon model: `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`.
- Unsigned CTC model: `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
- CTC vocabulary: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.

Host hashes were also checked after playback; the guest synthetic EPUB matched
its source hash after playback. The seed tar hash matched on host and emulator
before extraction. The first new emulator was stopped before installation when a
1.5 GiB temporary reservation failed with `Disk quota exceeded` despite `df`
showing free space. After an idle build cache was reclaimed, a new separate AVD
was created; a 1.5 GiB reservation succeeded after boot and a 512 MiB reservation
succeeded after staging. These successful checks do not guarantee future quota
availability or establish the cause of the earlier corrupted-model experiment.

The test used a dedicated ADB server and an explicit loopback emulator serial;
no physical device was connected or modified. The disposable AVD and virtual
display were stopped and only its uniquely created AVD directory was removed.
