//! Compile the mesm-tts engine, which upstream publishes only as WebAssembly.
fn main() {
    println!("cargo:rerun-if-changed=vendor/pdn");
    let mut build = cc::Build::new();
    build.files(["pdn.c", "engine.c", "wasm-rt-impl.c", "wasm-rt-mem-impl.c"].map(|file| format!("vendor/pdn/{file}")))
        .include("vendor/pdn").warnings(false).opt_level(3)
        // Check every access instead of installing signal handlers in the app.
        .define("WASM_RT_MEMCHECK_BOUNDS_CHECK", "1").define("WASM_RT_USE_MMAP", "0")
        // A failed check becomes an error, and a fused multiply is not a NaN bug.
        .flag_if_supported("-fno-math-errno").flag_if_supported("-ffp-contract=off").flag_if_supported("-std=gnu11");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64") { build.flag_if_supported("-msse4.1"); }
    build.compile("mesm_engine");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { println!("cargo:rustc-link-lib=m"); }
}
