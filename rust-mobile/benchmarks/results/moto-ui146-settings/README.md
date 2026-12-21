# Moto experimental settings stability

On 2026-11-11, experimental UI146 (APK SHA-256 `b739d5120c16fda74a8ed46280b4e1c71d412236d96e72bb5c0382cb6cde3743`) opened the synthetic lighthouse fixture and completed a Leokani benchmark run. In UI145, changing generation speed after playback caused the experimental preload status to appear, moving the open settings panel vertically; subsequent taps could hit another setting. UI146 hides that status while settings are open. `before.png` and `after.png` show the same panel position before and after starting preload, and `restored.png` shows four further speed changes returned to 1.00× without changing the dark theme. This is a narrow single-device interaction check; other layouts, accessibility and concurrent transitions remain untested.

After the test, the normal UI144 APK was reinstalled without clearing app data. Shared preferences confirmed generation speed 100%, dark theme and the original playback speed 125%.
