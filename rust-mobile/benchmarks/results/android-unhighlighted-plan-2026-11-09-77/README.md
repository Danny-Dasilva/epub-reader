# Unhighlighted Android text-row formatting

`FormatPlan` precomputes row formatting. The Android reader uses it to build
styled highlights for each visible row; most rows do not intersect either the
active or outgoing word. In that case it now emits its precomputed nonempty
formatting spans directly instead of preparing and sorting word-boundary cuts.
The highlighted and outgoing-word paths are unchanged. The existing 3,000-case
randomized equivalence test and two other standalone `format_plan.rs` tests pass.

This isolated host microbenchmark compares [the previous implementation](before.rs)
with the [current implementation](../../../apps/android/src/format_plan.rs)
on deterministic synthetic rows with no active or previous word. It first
asserts matching emitted ranges and formatting. Both versions allocate and
collect emitted segments, and run five alternating-order trials on one Linux
x86-64 AMD Ryzen Threadripper 7970X host; load and temperature were uncontrolled.
Results below are per row and do not include GPUI styles, shaping, rendering,
JNI, device power, or user-visible frame times. Some row shapes are deliberately
extreme and no claim is made about their frequency in actual books.

| Synthetic formatting ranges | Before median | After median |
| ---: | ---: | ---: |
| 0 | 2.3 ns | 2.1 ns |
| 10 | 49.4 ns | 44.3 ns |
| 100 | 240.9 ns | 174.5 ns |
| 1,000 | 1,470.1 ns | 913.4 ns |

The [raw samples](raw.txt) are tiny host timings, not evidence of improved
Android frame rate, battery life, word accuracy, or subjective smoothness.
The compiler version was Rust 1.97.1 with `-O`; run:

```sh
rustc +1.97.1 --edition=2021 --test rust-mobile/apps/android/src/format_plan.rs -o /tmp/format-plan-test
/tmp/format-plan-test
rustc +1.97.1 --edition=2021 -O rust-mobile/benchmarks/results/android-unhighlighted-plan-2026-11-09-77/bench.rs -o /tmp/format-plan-bench
/tmp/format-plan-bench
```

The current `format_plan.rs` SHA-256 at the time of the measurement was
`5a4d584742af99c3fb5c36be2d9646171591eeff9d85eec1d590e2d152083d11`.
The benchmark, prior implementation and raw output were hashed after the run;
the build is not hermetic.
