# Desktop completion persistence validation

A disposable one-sentence book was played through Leokani and an ALSA null
output in Xvfb. The script checks that the saved position records a finished
sentence and that its progress preview is 100%, then reopens the book. The
screenshots show completion in the reader, library and reopened reader. The
shared library tests also cover a 300-sentence book: the unfinished final
sentence displays 99%, and the confirmed completed sentence displays 100%.
The null sink does not establish audible quality or physical device timing.
