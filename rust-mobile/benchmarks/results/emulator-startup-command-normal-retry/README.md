# Normal playback pause and resume after startup fix

The normal APK SHA-256
`fb0b84884bd2c5f5ad4e1195c94a727d5b4ac812b85fdee260ebe50e0af0d2b7`
ran on a disposable Android 15 x86-64 emulator with ARM translation, local
Leokani/eSpeak assets and a 24-sentence synthetic book. A UI Automator test
paused playback, observed that the chapter position remained fixed for 3.5
seconds, resumed once, and observed the position advance. Queue information
remained visible. The test emitted its explicit pass marker and `OK (1 test)`;
the sampled crash buffer was empty. The no-default-features Android release
check also passed.

The first normal-build attempt used an AVD on `/tmp` and never reached the app:
its ADB connection stayed offline and the QEMU monitor reported `Disk quota
exceeded` during a screen capture. It was stopped and cleaned up. This retry
used a workspace-backed AVD and a private ADB server.

The emulator had silent output. This does not establish precise audible pause
or resume position, playback quality, every audio-focus or sleep-timer race, or
physical-device behavior. The Moto was not connected.
