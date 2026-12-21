# Media notification artwork on Moto

On 2026-11-11, an instrumented Android APK played a synthetic EPUB with a 600×900 JPEG cover on a Moto G 5G 2025. The phone's media card showed the matching cover behind the chapter title and author. A second synthetic EPUB with an invalid JPEG also completed the speech-output benchmark; its media card displayed the title and author without artwork. The synthetic books were closed after testing.

Cover data is decoded on a bounded single background worker, scaled to a maximum of 256 pixels on the longest side and encoded as a maximum 128 KiB JPEG. Input data URLs above 8 MiB and invalid or unusually dimensioned images are skipped. Both the start and completion of artwork work check the current playback job; an old decode cannot overwrite a replacement job. These checks did not independently stress concurrent job replacement, all supported image types or the input-size boundary. Screenshots were inspected on-device and not retained here because they include the system notification shade.

The normal APK (SHA-256 `fe124b472f9c8252edae0798d3645fbe11471004db54f4ded32ec02169196d9b`) passed ZIP, signature and 16 KiB ELF alignment checks, was installed without clearing app data, and launched. Artwork behavior was verified on the instrumented build rather than independently on this normal APK.
