# Sky ungrouped thousands

Standalone integers from 1,000 to 999,999 without commas can now receive word timing when a candidate cardinal reading matches both the frontend's isolated pronunciation and the entire utterance. All spoken components map to the original number, so their timings merge into one display interval. Leading zeros, embedded formats, long sentences and mismatching pronunciations remain unsupported.

The host eSpeak frontend accepted `1000`, `1234`, `2024`, `12000`, `100000` and `999999` in the sentence “She counted … stars.” A real Sky and CTC run for `She counted 1234 stars.` returned a merged interval of 0.940–2.760 seconds for source bytes 12..16; the audio contained 93,696 samples at 24 kHz. ONNX Runtime printed duplicate schema registration messages, but the probe exited successfully. The 27 focused Sky tests passed, including changed context and pronunciation rejection.

The default Android native library and debug APK built and passed staged asset, archive and signature checks. APK SHA-256: `62827f9e9773b26c5ae59303c7900d2a599909f4de32a68b43fee554e1b3dba4`. No ADB device was connected. These model estimates have not been compared with acoustic annotations, listening or Android playback.
