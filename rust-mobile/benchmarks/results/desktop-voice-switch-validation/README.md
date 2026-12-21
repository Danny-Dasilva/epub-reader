# Desktop voice switch validation

An Xvfb session with the synthetic search fixture switched from Leokani to
Phonon while playing, then back to Leokani while paused. The screenshots show
that the selected sentence and playing/paused control state are retained. The
script captures visual evidence and does not assert it. A separate ignored
native-output test used the Leokani model and ALSA null output, verified that
no audio frames reached the callback while the new session was paused, and
verified output after resume. Null output does not verify audible quality or
physical device behavior. The script uses local paths and a disposable library.
