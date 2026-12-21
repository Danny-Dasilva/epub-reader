# Android synthesis error and recovery

The normal APK (`fb7d277e59c0f9a5dc0d1d967c89434d19377f14dbb7b48b0fb121e78b90c1e6`)
ran a synthetic four-sentence chapter with local Leokani/eSpeak on a disposable
Android 15 x86-64 emulator using ARM translation and disabled audio output. The
third sentence contains private-use characters that the frontend cannot
pronounce; the other sentences are ordinary speech.

The [test](PlaybackErrorTest.java) started playback, observed the readable
sentence-error message after the reader had advanced to the failed sentence 3, and used
the [Skip sentence and continue](recovery.png) action. Playback reached the
end and a retained old action was rejected. See [test output](test-result.txt);
the crash buffer was empty. An earlier build required manual navigation to
skip the unsupported sentence; its [result](manual-recovery-result.txt) is
retained. The private ADB server and emulator were stopped after the run.

This exercises a real terminal synthesis error and user recovery, but the
normal producer stops after emitting the error; it does not reproduce the
separate synthetic case of a later item already queued behind an error. It
does not validate audible drain, sound quality, spoken TalkBack, other error
types, or physical-device behavior. A separate [boundary test](../emulator-recovery-boundaries/README.md)
checks a failed final sentence, a chapter crossing, and persisted progress.
The ARM64 release and no-default-feature checks passed, as did APK asset and
v2 signature verification.
