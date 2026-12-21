use std::{env, fs, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or("usage: epub-bench EPUB [iterations]")?;
    let iterations: usize = args.next().map(|s| s.parse()).transpose()?.unwrap_or(10);
    if iterations == 0 {
        return Err("iterations must be positive".into());
    }
    let bytes = fs::read(&path)?;
    let mut timings = Vec::new();
    let mut chapters = 0;
    let mut sentences = 0;
    for _ in 0..iterations {
        let start = Instant::now();
        let book = reader_epub::parse_epub(&bytes)?;
        timings.push(start.elapsed().as_secs_f64() * 1000.0);
        chapters = book.chapters.len();
        sentences = book.chapters.iter().map(|x| x.sentences.len()).sum()
    }
    println!(
        "{}",
        serde_json::json!({"path":path,"fileBytes":bytes.len(),"iterations":iterations,"parseMs":timings,"chapters":chapters,"sentences":sentences})
    );
    Ok(())
}
