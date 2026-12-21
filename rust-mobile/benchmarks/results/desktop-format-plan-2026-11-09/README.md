# Desktop formatting plan

The GPUI desktop reader now builds the same immutable formatting plan used by
the Android reader once per text row. Repainting a selected sentence and active
word overlays ranges on the plan, rather than scanning every formatting range
for every boundary on every update. The active word keeps priority over the
selected sentence, matching the prior desktop painter. Unknown formatting still
contributes boundaries. Existing row parsing continues to validate nonempty,
in-bounds UTF-8 formatting ranges.

The desktop binary test suite passed: **34 passed, 3 ignored**. It includes
3,000 generated comparisons of complete desktop HighlightStyle outputs from the
new painter against the previous painter, in addition to the shared format
plan's overlap, unknown-style, and Unicode-boundary checks. This is structural
and style equivalence, not a visual, acoustic, or physical-device test. A normal
desktop dev build also succeeded. Commands from `rust-mobile/apps/desktop`:

```sh
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
RUST_FONTCONFIG_DLOPEN=on CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
CARGO_BUILD_JOBS=2 cargo +1.97.1 test --locked --offline --bin narrator-desktop
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
RUST_FONTCONFIG_DLOPEN=on CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
CARGO_BUILD_JOBS=2 cargo +1.97.1 build --locked --offline --bin narrator-desktop
```

The shared pure-plan microbenchmark compared the old nested scan to the planned
interval overlay, not actual GPUI drawing. One uncontrolled x86-64 host run
with synthetic disjoint formatting, including one-time plan construction:

| Formatting ranges | Plan construction | Old overlay | Planned overlay |
| ---: | ---: | ---: | ---: |
| 10 | 0.0044 ms | 0.00061 ms | 0.00023 ms |
| 100 | 0.0356 ms | 0.0348 ms | 0.00153 ms |
| 1,000 | 0.0895 ms | 1.7824 ms | 0.0113 ms |
| 5,000 | 3.456 ms | 37.636 ms | 0.0586 ms |

The benchmark ran a single warm sequence on a shared host, with no controlled
CPU or thermal conditions. It excludes GPUI style construction, layout, device
memory, and end-to-end reader loading; no frame-rate or mobile performance claim
follows. Reproduce the same pure core using the retained Android benchmark:

```sh
rustc +1.97.1 --edition=2021 -O rust-mobile/benchmarks/results/android-format-plan-2026-11-09/benchmark.rs -o /tmp/narrator-desktop-format-bench
/tmp/narrator-desktop-format-bench
```
