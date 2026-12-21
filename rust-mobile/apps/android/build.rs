fn cached_start_modes(early: bool, benchmark: bool, reader_leokani: bool, sky_requested: bool) -> (bool, bool) {
    let fast = early && !benchmark;
    let sky = fast && (sky_requested || !reader_leokani);
    (fast, sky)
}

fn main() {
    // Benchmark transports use different ownership rules. Keep them on the
    // established path even when the experimental feature is also selected.
    println!("cargo:rustc-check-cfg=cfg(narrator_fast_cached_start)");
    println!("cargo:rustc-check-cfg=cfg(narrator_sky_early_cached_start)");
    let early = std::env::var_os("CARGO_FEATURE_EXPERIMENTAL_EARLY_CACHE_START").is_some();
    let benchmark = std::env::var_os("CARGO_FEATURE_BENCHMARK").is_some();
    let reader_leokani = std::env::var_os("CARGO_FEATURE_READER_VERIFIED_LEOKANI_FAST_START").is_some();
    let sky_requested = std::env::var_os("CARGO_FEATURE_EXPERIMENTAL_SKY_EARLY_CACHE").is_some();
    let (fast, sky) = cached_start_modes(early, benchmark, reader_leokani, sky_requested);
    if fast { println!("cargo:rustc-cfg=narrator_fast_cached_start"); }
    if sky { println!("cargo:rustc-cfg=narrator_sky_early_cached_start"); }
    if early && benchmark { println!("cargo:warning=Fast cached startup is disabled for benchmark transports"); }
    // NDK r27 does not default to 16 KiB ELF alignment. Restrict this to the
    // Android cdylib; host tools and dependencies retain their own settings.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-z,max-page-size=16384");
        println!("cargo:rustc-cdylib-link-arg=-Wl,-z,common-page-size=16384");
    }
}

#[cfg(test)]
mod tests {
    use super::cached_start_modes;

    #[test]
    fn feature_modes_keep_benchmarks_and_sky_separate_from_default_leokani() {
        assert_eq!(cached_start_modes(false, false, false, false), (false, false));
        assert_eq!(cached_start_modes(true, false, true, false), (true, false));
        assert_eq!(cached_start_modes(true, false, true, true), (true, true));
        assert_eq!(cached_start_modes(true, false, false, false), (true, true));
        for reader in [false, true] { for sky in [false, true] {
            assert_eq!(cached_start_modes(true, true, reader, sky), (false, false));
        }}
    }
}
