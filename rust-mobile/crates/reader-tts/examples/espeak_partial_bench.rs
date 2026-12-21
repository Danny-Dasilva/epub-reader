//! Local frontend latency probe. No model inference or Android timing.
use reader_tts::espeak::Espeak;
use std::time::Instant;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let library=std::env::args().nth(1).ok_or("usage: espeak_partial_bench LIBESPEAK")?;
    let data=std::env::var_os("ESPEAK_TEST_DATA").map(std::path::PathBuf::from);
    let espeak=Espeak::load(library,data.as_deref())?;
    let texts=[("complete", "The ocean rolls gently.".to_owned()),
        ("partial", "The temperature fell to −5°C.".to_owned()),
        ("bounded_32_splits", format!("{}−5°C.", "word ".repeat(32))),
        ("bounded_middle", format!("{}−5°C {}", "word ".repeat(16), "word ".repeat(16)))];
    for (name,text) in texts {
        espeak.phonemize_with_provenance(&text)?;
        let mut timings=Vec::new();
        let mut mapped=0;
        for _ in 0..100 {
            let start=Instant::now();
            let result=espeak.phonemize_with_provenance(&text)?;
            timings.push(start.elapsed().as_micros());
            mapped=result.provenance.map_or(0,|value|value.len());
        }
        timings.sort_unstable();
        println!("{{\"name\":\"{name}\",\"bytes\":{},\"iterations\":{},\"mapped_spans\":{mapped},\"median_us\":{},\"p95_us\":{},\"max_us\":{}}}",text.len(),timings.len(),timings[50],timings[95],timings[99]);
    }
    Ok(())
}
