# Sky decimal transcript and alignment

Sky can now map a standalone decimal with an integer from 0 through 99 and one to three fractional digits to spoken words. Every spoken part retains the original decimal's source range so alignment results merge into one visual highlight. The isolated decimal and full sentence must both match eSpeak's pronunciation; unsupported contexts, ambiguous numeric formats, longer sentences and pronunciation mismatches fall back to sentence highlighting.

The host frontend matched `She measured 12.50 meters.` to `twelve point five zero` with source range `13..18`. The Sky model and uint8 CTC model produced the [merged interval](alignment.txt) `0.860..2.200` seconds for that range, from 80,128 PCM frames at 24 kHz. ONNX Runtime emitted duplicate schema-registration messages to stderr even though this probe exited successfully. Twenty-six Sky tests passed, including rejected mismatches and ambiguous inputs. The Android release library and debug APK built and passed staged asset, archive and signature verification.

This single model output has not been checked against independent acoustic annotations, listening, Android playback or a physical device. It does not establish general decimal pronunciation or word-boundary accuracy. No ADB device was connected during this check.
