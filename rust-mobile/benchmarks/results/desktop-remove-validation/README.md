# Desktop library removal validation

The script starts the desktop reader with a disposable copy of the synthetic
search library on an isolated Xvfb display. It checks that Cancel leaves the
stored book present, then confirms removal and asserts that the copied book file
and library index entry are gone. Screenshots show the library, confirmation,
cancelled state and resulting empty library. The script uses machine-specific
paths and cleans up its temporary library after the run.
