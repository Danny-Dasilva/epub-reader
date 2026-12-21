# Visible-sentence progress migration

On 2026-11-12 a silent Android 15 x86-64 emulator with ARM translation, KVM,
and a 720×1604 / 280 dpi viewport used the synthetic
`../emulator-sky-live/fixture.epub`. Its chapter has a hidden duplicate title.
No voice model was installed.

The previous build, APK SHA-256
`0217ecb09ae85b88a3fa6e2ba4c6c6a16a93d075e6cc2047d01e48dbb5ab7b12`,
saved a location at the second visible sentence and showed 40% on the library
card ([before](before.png)). The updated build, APK SHA-256
`a869387a673fb7f598124a87e3fa3ea206605f9ed4405e06d4568eef2d772f09`,
was installed over it without clearing data. The card refreshed to 25%
([after](after.png)); reopening showed sentence 2 of 4, chapter progress 25%
and book progress 25.0% ([details](details.png)). The synthetic bookmark fields
were identical before and after, while the display preview changed from 40%
to 25% and gained accounting version 1
([before data](before-library.json), [after data](after-library.json)).

This checks one small book and an in-progress position, without speech or a
physical device. Legacy previews are rebuilt on bounded background reads;
books too large for that optional background pass may lack an updated preview
until opened. Completion, supplementary chapters, invalid indexes and legacy
preview replacement have host coverage; a multi-chapter phone test is still
needed.
