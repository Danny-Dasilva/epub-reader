//! Host-only memory probe for independently loaded contextual frontends.
use reader_tts::g2p_context::ContextG2p;
use std::{error::Error, hint::black_box, time::Instant};

fn rss_kib() -> Result<u64, Box<dyn Error>> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let value = status.lines().find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|line| line.split_whitespace().next()).ok_or("VmRSS unavailable")?;
    Ok(value.parse()?)
}
fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("usage: context_memory G2P_DIR")?;
    println!("initial_rss_kib={}", rss_kib()?);
    let started = Instant::now();
    let mut first = ContextG2p::load(&path)?;
    println!("first_rss_kib={} load_ms={}", rss_kib()?, started.elapsed().as_millis());
    let started = Instant::now();
    let mut second = ContextG2p::load(&path)?;
    println!("second_rss_kib={} load_ms={}", rss_kib()?, started.elapsed().as_millis());
    let text = "The amber lantern glows beside the window.";
    let a = first.phrase_words(text)?;
    let b = second.phrase_words(text)?;
    if a != b { return Err("frontend outputs differ".into()); }
    black_box(&first); black_box(&second);
    println!("both_used_rss_kib={}", rss_kib()?);
    drop(second);
    println!("after_drop_rss_kib={}", rss_kib()?);
    black_box(&first);
    Ok(())
}
