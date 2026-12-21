# Sentence preparation colors

On 2026-11-11, the normal Android build was linked and packaged using the existing Cargo target and offline Gradle cache. APK SHA-256 `ac8a8948a3f3910f9ffd29e6bc94c83b078b80f552f16497b5ddec1824f55d26`; ZIP integrity and APK signature verification passed. It was installed on the Moto without clearing app data and its process started. The phone was subsequently displaying another app, so no reader screenshot or visual interaction test was taken.

The reader and timeline now derive their sentence states from the same coalesced runs. Visible row-local sentence ranges receive static web-style orange colors for waiting/queued, preparation, and retained or word-timed audio. Host tests passed for overlapping format, sentence and word boundaries and for palette text contrast. The active word's background takes priority. States represent the existing bounded queue/cache inventory, not guaranteed chapter-wide preparation.

The preparation pulse, actual on-device appearance, seek/cancellation state changes, frame pacing and full reader parity remain unverified or incomplete. A no-default-features metadata check was stopped early because it started rebuilding a separate set of dependencies and preserving disk space takes priority; it did not pass or fail. No acoustic timing or sentence-transition audio validation was performed in this pass.
