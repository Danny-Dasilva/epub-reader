# Desktop text size validation

An Xvfb session opened a disposable 120-sentence fixture, increased reading
text from 20 to 26, checked the saved preference, and reopened the app. The
screenshots show the initial and restored sizes and the two-row toolbar at
1024×768. Screenshots were visually inspected; the script checks the saved
value but not the rendered text. The unit tests cover bounds and persistence.
Paths are local to the test machine; this does not validate mobile or audio.
