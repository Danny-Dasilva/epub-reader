# Skip controls with a hidden duplicate heading

A silent Android 35 x86-64 emulator with ARM translation ran experimental Sky
and accessibility APK SHA-256
`ca3e9e7a1a0b95dcb736dcea7ada2881d3ae8ac7eb256be9a7c66e9e779744e3`.
The synthetic `../emulator-chapter-fence-races/fixture.epub` has ten stored
entries and nine visible entries in its first chapter. No voice was installed.

From [sentence 1 of 9](initial.png), tapping +15 selected
[sentence 5 of 9](forward.png), stored as source index 5
([library state](forward-library.json)). Tapping −15 returned to
[sentence 1 of 9](backward.png), stored as source index 1
([library state](backward-library.json)). The resulting missing-model notice is
expected for this fixture. The sampled [event buffer](events.txt) contained no
crash or ANR events.

This checks two stopped-reader button taps and source-position persistence on
one synthetic duplicate-heading book. Playback, audible output, paused state,
other chapter shapes, rapid taps and physical-device behavior remain untested.
The candidate was not installed on the Moto.
