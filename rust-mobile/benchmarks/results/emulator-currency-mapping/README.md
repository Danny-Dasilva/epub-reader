# Currency highlighting on Android

Fresh baseline and candidate Android 15 x86-64 emulators with ARM translation ran the same eight-sentence Leokani fixture. The [baseline frame](baseline/frame-10.png) shows an untimed-word warning and eight retained sentences without word timing. The [candidate frame](candidate/frame-10.png) shows the full `$1,000` range highlighted, with the warning absent in that frame. Each run captured 70 frames and had an empty crash buffer.

These silent screenshots do not independently measure acoustic word boundaries, sentence transitions, rendering smoothness, or physical-device performance. The Moto was absent from ADB. The candidate APK SHA-256 was `7f5c4b5651de43fb1eb55cbaa0eb734b7219873f560322fb796f76c1aed6664f`.
