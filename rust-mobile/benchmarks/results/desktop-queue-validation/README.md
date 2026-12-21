# Desktop queue display validation

Ran the desktop reader with the 120-sentence synthetic search fixture, Leokani,
Xvfb at 1024×768 and an ALSA null output. `playing.png` shows the reader playing
sentence 114 while sentence 115 is still preparing and is excluded from the
queued count. The null sink and synthetic fixture do not validate acoustic
quality or Android device behavior. The desktop test suite passed 88 tests,
with 5 ignored; its completion-state test also covers partially registered
sentences and pruning of old completion markers.
