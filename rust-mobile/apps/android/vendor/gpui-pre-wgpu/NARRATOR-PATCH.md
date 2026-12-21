# Local Android font-cmap patch

Based on `gpui-pre-wgpu` 0.3.6 from crates.io, licensed Apache-2.0 (see
`LICENSE-APACHE`). The Android workspace uses this local copy. Other workspaces
continue to use their own dependency resolution.

The upstream font resolver rejected faces that do not map the Latin character
`m`. A valid script-specific face can omit Latin altogether, including Noto
Naskh Arabic. The local change retains a face if its Unicode cmap contains at
least one printable, non-whitespace mapped glyph; it retains the original fast
path for fonts with `m` and the existing empty-font rejection.

This change makes such fonts eligible for fallback. It does not fix GPUI's
right-to-left wrap, caret, or word-background geometry. Those remain separately
tracked in `../../../../prototypes/highlight/rtl-experiment/README.md`.
