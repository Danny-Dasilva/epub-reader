# Desktop current-word fade validation

An Xvfb run with Leokani, a disposable one-sentence book and an ALSA null sink
captured several different intermediate highlight colors during presented
words. The screenshots show different word samples, not a continuous motion
recording. Unit tests cover the 120 ms deadline, reduced motion, palette
contrast floors, and active-word paint opacity. This check does not establish
perceived smoothness, audio alignment accuracy, or physical-device behavior.
The script uses machine-specific paths and its pixel check is heuristic.
