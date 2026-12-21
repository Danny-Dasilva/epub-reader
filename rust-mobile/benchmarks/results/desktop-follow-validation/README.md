# Desktop follow validation

A disposable 120-sentence book ran in Xvfb with a null audio sink. Screenshots
show top and center positioning during playback, and a manual scroll suspending
follow. The script checks the stored top/center setting and captures restoration
after restart. The follow label was shortened after this capture to avoid a
wrapped toolbar. Unit tests cover one-advance suspension, preference storage,
and the shared geometry. These checks do not establish physical-device audio
or scrolling smoothness. Paths are machine-specific.
