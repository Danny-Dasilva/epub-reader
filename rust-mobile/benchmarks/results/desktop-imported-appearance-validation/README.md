# Desktop imported appearance validation

A disposable library was seeded with the synthetic web backup's preferences.
The Xvfb screenshots show the explicit appearance action, its application of
sepia, and the restored appearance after restart. The script checks the saved
sepia and 26-pixel preferences; screenshots were visually inspected. Shared
library tests cover partial, absent, and invalid preference fields. This run
starts with already imported preferences and does not exercise the file picker.
Paths in the script are specific to this machine.
