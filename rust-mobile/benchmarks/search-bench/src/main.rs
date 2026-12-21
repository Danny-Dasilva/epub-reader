use reader_search::SearchIndex;
use std::{hint::black_box, time::Instant};

fn rss_kib() -> Option<u64> {
    std::fs::read_to_string("/proc/self/status").ok()?.lines()
        .find(|line| line.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count: usize = std::env::args().nth(1).unwrap_or("30000".into()).parse()?;
    if !(1..=1_000_000).contains(&count) { return Err("count out of range".into()); }
    let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))?;
    book.chapters.truncate(1);
    let prototype = serde_json::to_value(&book.chapters[0].sentences[0])?;
    let mut sentences = Vec::with_capacity(count);
    for index in 0..count {
        let mut sentence: reader_epub::Sentence = serde_json::from_value(prototype.clone())?;
        sentence.id = format!("s{index}");
        sentence.text = format!("Sentence {index} contains ordinary words and repeated prose.{}", if index + 1 == count { " needle" } else { "" });
        sentences.push(sentence);
    }
    book.chapters[0].sentences = sentences;
    let before = rss_kib();
    let now = Instant::now();
    let index = SearchIndex::new(&book);
    let build_ms = now.elapsed().as_secs_f64() * 1000.;
    let after = rss_kib();
    let mut queries = serde_json::Map::new();
    for query in ["absentword", "needle", "ordinary"] {
        let mut runs = Vec::new();
        let mut count = 0;
        for _ in 0..20 {
            let now = Instant::now();
            count = black_box(index.search(query, 50)).len();
            runs.push(now.elapsed().as_secs_f64() * 1000.);
        }
        queries.insert(query.into(), serde_json::json!({"runs_ms": runs, "matches": count}));
    }
    println!("{}", serde_json::json!({"kind":"rust-index", "synthetic_sentences":count,
        "source":"synthetic corpus generated in memory", "rss_before_kib":before,
        "rss_after_index_kib":after,"build_ms":build_ms,"queries":queries}));
    Ok(())
}
