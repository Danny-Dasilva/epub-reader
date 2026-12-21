# Playback waiting-count check

An audio-disabled Android 35 x86-64 emulator with ARM translation, 720 × 1604
resolution and 280 dpi ran the experimental-Sky candidate APK SHA-256
`3b5256b0ab1ad3da782bfeb2c38f0e112cab0a7d03aa95507140a48b06ba7b66`.
The synthetic duplicated-heading EPUB from `../emulator-chapter-fence-races/`
and the local Leokani model and eSpeak assets were staged in the disposable
emulator. The stopped reader showed a preparation queue ([import](import.png));
after starting playback, the screen showed the renamed awaiting-preparation
count and later showed retained and handoff counts with a progressing track
([loading](playback.png), [playing](playing-later.png)).

These screenshots demonstrate the live UI path but do not identify every
sentence in the sampled sets and therefore do not prove an overlap occurred.
The host test covers overlapping retained, handoff and submitted-ahead keys,
chapter and range clipping, and duplicate exclusion. The 21 timeline and queue
state host tests and Android release build passed. The APK passed archive and
v2-signature checks and was installed on the dozing Moto without clearing data
or launching it. Snapshot sources can still change between samples. Audible
continuity, acoustic highlighting accuracy, physical-device interaction and
complete web parity remain unverified.
