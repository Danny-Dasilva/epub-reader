# Android Sky JPEG highlighting

The normal APK `6cc17d27b25257635d0c6818d9008d164d1b6610569044471ec6aa379df1084b`
ran on a disposable Android 15 x86_64 emulator with ARM translation and no
audio output. The fixture repeats `The JPEG arrived.` with Sky and precise
word timing enabled. In the compatible-model run, the reader visibly marked
[JPEG](compatible/frame-33.png) as one displayed word and then marked
[arrived](compatible/frame-34.png); the crash buffer was empty. This checks
sampled visual behavior, not timing against speech or smooth animation.

The first run used the signed-int8 CTC model, which this translated emulator
could not execute (`ConvInteger` was unavailable). The second uses the local
unsigned-int8 model under the expected test filename, as in earlier emulator
alignment tests. Neither run establishes Moto behavior. `run.py` creates only
a disposable emulator and stages local models; it requires the local Android
SDK paths shown in the script and the normal APK to have been built first.
