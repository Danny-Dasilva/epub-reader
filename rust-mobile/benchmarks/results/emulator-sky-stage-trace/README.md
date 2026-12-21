# Sky synthesis and alignment stage trace

A debug benchmark build with `benchmark-sentence-trace` and
`benchmark-sentence-cache` ran the synthetic
`../emulator-chapter-fence-races/fixture.epub` on a disposable Android 35
x86-64 emulator using ARM translation and disabled audio. APK SHA-256:
`816d929e1dfbefdcf8070ad3e966ef77d4f6daf022a00c4e599c87d399c2cd75`.
Sky, eSpeak and CTC assets were staged from local files. The trace was invoked
through the debug receiver with model `sky`; the general `android-device.py`
runner does not yet support Sky.

| Item | Generated audio | Synthesis | Transcript check | Alignment |
| --- | ---: | ---: | ---: | ---: |
| Chapter heading | 0.544 s | 5.149 s | 0.003 s | 1.015 s |
| First prose sentence | 5.675 s | 52.723 s | 0.010 s | 10.659 s |

Durations are differences between `monotonic_ns` events in [trace.log](trace.log);
PCM frames use 24 kHz. Both transcript checks and alignments reported success.
The next sentence started but had not completed when this snapshot was taken.
The output queue and instrumentation add overhead; this is one unpaired
software-emulator run, not a device benchmark or acoustic timing assessment.

Two earlier attempts with `-gpu swiftshader_indirect` crashed the emulator
process before the receiver became ready. Their logs report SPIR-V source
language errors; the cause was not established. The successful host-GPU-mode
retry reported that hardware rendering was unavailable and used software
rendering. The captured Android event buffer was empty.
