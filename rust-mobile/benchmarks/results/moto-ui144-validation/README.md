# Moto UI144 timeline regression

On 2026-11-11, the normal UI144 APK (SHA-256 `da0932bd6b4f943f108ffbcf56dec053470eaaebbc979015af1fc3598ac87fe0`) ran the synthetic lighthouse EPUB with Leokani. The benchmark completed, reporting 201.37 ms from synthesis start to first PCM, 258.82 ms from synthesis start to first output write, and zero pre-drain underruns over a 5.62-second sampled interval. This is one synthetic run and does not prove audible continuity or word-boundary accuracy.

`completed.png` shows the corrected marker at the end of the track when chapter progress is 100%. `before-drag.png` and `after-drag.png` show an in-track drag moving the selected sentence from 1 of 4 to 4 of 4 while stopped. Cancellation, playback-time seeking, longer chapters and accessibility remain untested.
