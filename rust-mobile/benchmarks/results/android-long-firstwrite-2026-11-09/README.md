# Phonon gated pipeline: long PCM smoke

An optimized assertion-enabled Android diagnostic APK was built with
`benchmark-pipeline-first-write,benchmark-sentence-trace,benchmark-output-trace`.
The [numeric fixture](fixture-numbers.epub) contains one 189-character sentence
of nine repeated 20-digit numbers. The Android 15 ARM-translated emulator had
audio disabled. In this one uncontrolled run, Phonon generated **931,200 frames
at 24 kHz (38.8 seconds)**. The gated pipeline reported its first output write,
started the next sentence, and reached the pre-drain output snapshot with five
segments, `session_alive=true`, `output_failed=false`, `producer_error=false`,
and two reported underruns. The snapshot is taken before final drain and does
not prove audible or complete playback. The exact run is in
[trial-numbers.json](trial-numbers.json), with trace events in
[logcat.jsonl](logcat.jsonl).

The numeric sentence produced **zero word intervals**. Its very large numbers
are unsupported by the spoken-text normalizer, so this run does not prove that
an otherwise-alignable transcript longer than 20 seconds reaches the CTC
duration check. It tests that the experimental pipeline can transport long
generated PCM and continue to later segments, not word accuracy, intelligibility,
sentence transitions, cancellation, real-device behavior, or actual listening.
The synthetic repeated numeric input is a stress case, not a representative
book passage. Host generation of that same input produced 45.04 seconds, showing
that duration cannot be assumed across runs or platforms.

Two earlier fixtures used 80 and 100 space-separated `W` characters. They
generated only 16.24 and 15.68 seconds on the emulator, respectively, so they
did not exercise the >20-second case. Both reached five output segments and a
pre-drain snapshot, but their first `alignment_complete` event exceeded Android
logcat's line limit and was cut at 4,053 bytes. The runner could not parse the
event and was manually interrupted after the output snapshot; neither runner
returned a completed report. The truncated lines and interruption traces are
retained in `logcat.jsonl`, `trial.err`, and `trial-100.err`. This is a diagnostic
logging limitation, not evidence that the alignment was accurate or complete.

The tested APK SHA-256 and selected immediately-after-build source hashes are
in [source-hashes-after-build.txt](source-hashes-after-build.txt). Other agents
were editing the shared workspace during the build; these hashes are not proof
of a frozen source snapshot. The original APK and staged JNI were restored;
library JSON SHA-256 before and after matched. The feature remains gated.
