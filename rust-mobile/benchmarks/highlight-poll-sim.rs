//! Idealized polling-schedule comparison, not an audio or rendering benchmark.
//! Input: whitespace-separated start/end frame pairs, one word per line.
#[path = "../apps/android/src/highlight_poll.rs"]
mod highlight_poll;

use std::{env, fs};

fn main() {
    let args: Vec<_> = env::args().collect();
    assert!((4..=5).contains(&args.len()), "usage: highlight-poll-sim WORDS.txt CLOCK_LAG_MS POLL_OVERHEAD_MS [SPEED_PERCENT]");
    let lag: u64 = args[2].parse().unwrap();
    let overhead: u64 = args[3].parse().unwrap();
    let speed: u32 = args.get(4).map_or(100, |value| value.parse().unwrap());
    assert!((1..=400).contains(&speed), "speed must be 1..=400 percent");
    let words: Vec<(u64, u64)> = fs::read_to_string(&args[1]).unwrap().lines().map(|line| {
        let mut fields = line.split_whitespace();
        let start = fields.next().unwrap().parse().unwrap();
        let end = fields.next().unwrap().parse().unwrap();
        assert!(start < end && fields.next().is_none());
        (start, end)
    }).collect();
    assert!(!words.is_empty() && words.windows(2).all(|w| w[0].1 <= w[1].0));
    let edge_ms = |frame: u64| (u128::from(frame) * 100).div_ceil(24 * u128::from(speed)) as u64;
    let finish = edge_ms(words.last().unwrap().1) + lag + 100;
    let modes = if speed == 100 { vec!["fixed", "adaptive"] }
        else { vec!["fixed", "adaptive-unscaled", "adaptive"] };
    for mode in modes {
        let mut samples = 0u64;
        let mut misses = 0u64;
        let mut delay_sum = 0u64;
        let mut delay_max = 0u64;
        for phase in 0..33 {
            let mut time = phase;
            let mut observations = Vec::new();
            while time <= finish {
                let frame = (u128::from(time.saturating_sub(lag)) * 24 * u128::from(speed) / 100) as u64;
                observations.push((time, frame));
                let delay = match mode {
                    "adaptive" => highlight_poll::delay_ms(&words, frame, false, 24_000, speed, |w| w.0, |w| w.1),
                    "adaptive-unscaled" => highlight_poll::delay_ms(&words, frame, false, 24_000, 100, |w| w.0, |w| w.1),
                    _ => 33,
                };
                time += delay + overhead;
            }
            samples += observations.len() as u64;
            for &(start, end) in &words {
                if !observations.iter().any(|&(_, frame)| frame > 0 && start <= frame && frame < end) { misses += 1; }
                for edge in [start, end] {
                    if let Some(&(at, _)) = observations.iter().find(|&&(_, frame)| frame > 0 && frame >= edge) {
                        let delay = at.saturating_sub(edge_ms(edge));
                        delay_sum += delay;
                        delay_max = delay_max.max(delay);
                    }
                }
            }
        }
        println!("{} samples={} missed_words={} mean_edge_delay_ms={:.3} max_edge_delay_ms={}",
            mode, samples, misses,
            delay_sum as f64 / (33 * words.len() * 2) as f64, delay_max);
    }
}
