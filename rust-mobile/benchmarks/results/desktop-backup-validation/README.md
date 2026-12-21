# Desktop web backup import validation

The desktop unit test imports a synthetic web backup from disk, checks its
progress preview, verifies that a duplicate preserves newer native progress,
and checks that invalid input leaves that progress intact. An Xvfb session
shows the library import action and the request to choose a file. The isolated
session did not present a usable desktop file portal, so it did not exercise
file selection end to end; that requires a normal desktop session. The picker
script uses machine-specific paths and a disposable library.
