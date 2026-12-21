# Web chapter timeline hover

The Rust-backed web reader now shows the hovered sentence's track state and position for mouse users. It uses the same state priority as the painted track, updates as playback and preparation change, and does not change the slider value or its accessible description. Touch pointer movement does not show the hover label; the existing seek preview remains available during a drag. Chapter changes and pointer exit clear the hover.

The mocked [browser timeline test](../../../apps/web/test-timeline-reader.mjs) checked an aligned hover, both track edges at wide and 320-pixel viewports, no slider or accessible-value change, pointer exit, touch-pointer suppression, drag seeking and playback controls. The [capture](hover.png) shows the aligned state. The responsive-reader, timeline and shell-cache tests passed, as did Chromium offline voice-cache migration. The shell cache advanced to v91.

This validates simulated pointer input and mock audio in Chromium, not a physical mobile browser, actual speech timing, spoken screen-reader output or full UI parity. The Moto was absent from ADB.
