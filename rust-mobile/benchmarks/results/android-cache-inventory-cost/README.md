# Retained-inventory scan cost

During playback, the Android reader polls queue state every 120 ms and scans
the retained sentence cache to classify locations as retained, aligned or
untimed. The [host probe](probe.rs) calls the actual generic classifier with
synthetic keys and values; it does not load models or exercise Android locks,
JNI, the UI thread or rendering. Three optimized runs are in [host-results.txt](host-results.txt).

At 512 entries, the largest synthetic case that fits the normal 8 MiB cache
budget using the app's minimum 16 KiB per-entry accounting, the scan averaged
25.5–25.9 µs on this host. At 256 entries it averaged 12.0–12.3 µs. The
1,024-entry case intentionally exceeds that accounting limit and is included
only as a scaling point. The probe uses cheap synthetic voice keys, so these
numbers are not representative Moto latency, CPU utilization or energy use.

This does not show that an invalidation cache would improve device playback;
adding one would also need to remain correct across cache replacement, trim,
voice identity and session changes. No polling or playback behavior changed.
The Moto was not connected. Reproduce from the repository root with
`rustc +1.97.1 --edition=2024 -O -A dead_code rust-mobile/benchmarks/results/android-cache-inventory-cost/probe.rs -o /tmp/narrator-cache-inventory-probe`
and run the resulting executable.
