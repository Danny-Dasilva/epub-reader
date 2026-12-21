# Desktop word timing source validation

With a disposable one-sentence book, local Phonon and alignment models, Xvfb,
and an ALSA null output, the test captured a presented word in the ASR color.
The script checks for a green rendered region; the screenshot was visually
inspected. Its first exact-RGB check missed the rendered color and was replaced
with a tolerance. The desktop unit tests cover source propagation across word
and gap intervals and color selection in all three themes. The separate
Leokani null-output smoke test verifies its timings are not labeled ASR.
These checks do not establish audible transition quality, measured word timing
accuracy, animation smoothness, or physical device behavior.
