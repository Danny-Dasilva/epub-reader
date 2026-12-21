# Desktop voice preference validation

Using a disposable library and Xvfb, the script selected Phonon while launched
with a Leokani override, checked the saved JSON, and relaunched without the
override. The restored screenshot shows Phonon. A further Leokani override
shows Leokani without changing the saved Phonon choice. The script checks the
saved file and captures screenshots; the UI screenshots were visually inspected.
The test does not play audio. Paths in the script are specific to this machine.
