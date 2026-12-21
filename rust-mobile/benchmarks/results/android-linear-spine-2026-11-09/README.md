# Android supplementary-spine smoke

On an Android 15 ARM-translated emulator, a temporary EPUB with a leading
`linear="no"` supplementary chapter followed by two linear chapters opened
at [the first linear chapter](initial.png). The previous-chapter button opened
[the supplementary notes](manual-notes.png). This visual smoke checks initial
selection and manual access; it does not exercise continuous audio, sentence
navigation across the boundary, TalkBack, or a physical phone. Shared cursor
and navigation tests separately cover sequential skipping.

Fixture SHA-256:
`18d39ffd31ec4996c639f74d71e6abac8044f32040c949c0a43dbe6b0a0f570f`.
The temporary fixture was removed and the original emulator library JSON was
restored with matching SHA-256. No device data was cleared.
