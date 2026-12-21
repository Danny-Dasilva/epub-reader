# Moto pre-alpha validation, 2026-11-10

Device: Moto G 5G 2025, ADB serial ZT422B5FJV. Installed benchmark-enabled debug APK SHA-256 `41a6aeee605db899ed724959366b8450b7d41e748855a9849900e346ab0c8899`; provisioned Leokani/eSpeak and Phonon/CTC model assets. The six Phonon/CTC assets were checked against host SHA-256 values. The phone was not previously running the app.

The Leokani run completed: synthesis to first output-write start 306.55 ms; 2.275 seconds of synthesized audio; pre-drain underrun delta 0. See `leokani.json` for full events and limitations. This is one run and is not proof of smooth sentence transitions, accurate word highlighting, or good perceived sound.

The following Phonon run did not reach reader_ready after chapter preparation; a retry after force-stopping the app exhibited the same symptom while the device reported Dozing and its lock screen was showing. The benchmark emits reader_ready on a rendered frame, so the display state is a plausible cause, not proof. A run with the phone unlocked and screen awake is needed. `phonon-stalled.log` preserves the first attempt.
