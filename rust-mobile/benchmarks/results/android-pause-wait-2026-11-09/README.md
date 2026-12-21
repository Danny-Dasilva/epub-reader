# Android pause-wait smoke

On an Android 15 ARM-translated emulator with audio disabled, the normal debug
APK opened the existing synthetic test book and began playback. The control
changed to [Resume when paused](paused.png), and back to [Pause on resume](resumed.png).
The media-session dump subsequently reported `PLAYING`, position 33,945 ms and
no error. This is a single control-state smoke, not a measurement of audible
output, pause or resume latency, phone power, or behavior on real audio routes.
The screen also reported unavailable pronunciation mapping for some words;
this trial does not validate highlight coverage or timing.

The app was force-stopped and the backed-up library JSON restored with matching
SHA-256 before relaunch. No book files or device data were cleared. Host tests
separately exercise missed notifications, cancellation while paused, and a
blocked platform pause call.
