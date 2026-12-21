# Chapter-end timer in the default Android build

The normal build now includes the previously opt-in chapter-boundary fence.
It holds next-chapter submission until the current chapter's submitted frames
have presented and the timer pause is acknowledged. A timer armed after the
next chapter has already been admitted is rejected with an explanation. If the
fence cannot guarantee the boundary, it retains a bounded fallback and shows
the existing warning. Loss of pause state after a timer edit now enters that
fallback instead of reporting a confirmed release.

On a silent Android 35 emulator with Leokani and the two-chapter fixture from
`emulator-default-chapter-timer`, the [armed timer](armed.png) produced a
[pause at the end of chapter one](paused.png). Resume reached
[chapter two and book completion](resumed.png). A subsequent run with the
timer off also [completed the book](timer-off.png); the [events](events.txt)
record both next-chapter admissions. Fourteen host gate tests passed. Earlier
opt-in tests covered a forced admission race, rearming, late rejection and a
forced fallback; they did not exercise this exact build or real audio.

The ARM64 release build passed with Rust 1.97.1. APK SHA-256
`a22f5f5e64ff7b7ac4757fedc79080e68b189b07d9147372be2c2eb7155b53df`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening it. This short silent emulator run does not
prove audible boundary accuracy, uninterrupted transitions, real platform
failure behavior, device route or lifecycle behavior, or full timer parity.
