//! Exploratory in-memory parse vs serialization study, not an app benchmark.
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use std::{
    error::Error,
    io::{Read, Write},
    time::Instant,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: reader-cache-study BOOK.epub [TRIALS]")?;
    let trials: usize = args.next().unwrap_or_else(|| "5".into()).parse()?;
    if trials == 0 {
        return Err("trials must be positive".into());
    }
    let epub = std::fs::read(&path)?;
    let book = reader_epub::parse_epub(&epub)?;
    let start = Instant::now();
    let json = serde_json::to_vec(&book)?;
    let serialize_ms = start.elapsed().as_secs_f64() * 1000.;
    let start = Instant::now();
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&json)?;
    let compressed = encoder.finish()?;
    let compress_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::new();
    for iteration in 0..trials {
        // Rotate the order to reduce fixed ordering bias, while retaining all
        // raw samples. This does not clear OS or allocator caches.
        let mut timings = [0.; 3];
        for operation in 0..3 {
            let operation = (operation + iteration) % 3;
            let start = Instant::now();
            let parsed: reader_epub::Book = match operation {
                0 => reader_epub::parse_epub(&epub)?,
                1 => serde_json::from_slice(&json)?,
                _ => {
                    let mut decoder = GzDecoder::new(compressed.as_slice());
                    let mut data = Vec::new();
                    decoder.read_to_end(&mut data)?;
                    serde_json::from_slice(&data)?
                }
            };
            timings[operation] = start.elapsed().as_secs_f64() * 1000.;
            // Validate full document parity outside the measured boundary.
            if serde_json::to_vec(&parsed)? != json {
                return Err("document mismatch".into());
            }
        }
        runs.push(
            serde_json::json!({"iteration":iteration,"parse_epub_ms":timings[0],
            "deserialize_json_ms":timings[1],"decompress_and_deserialize_ms":timings[2]}),
        );
    }
    println!(
        "{}",
        serde_json::json!({"file":path,"epub_bytes":epub.len(),
        "parsed_json_bytes":json.len(),"gzip_fast_bytes":compressed.len(),
        "serialize_once_ms":serialize_ms,"compress_once_ms":compress_ms,"runs":runs})
    );
    Ok(())
}
