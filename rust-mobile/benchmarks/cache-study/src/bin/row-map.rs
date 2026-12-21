//! Compare sentence-to-row lookups using the actual Android row planner.
#[path = "../../../../apps/android/src/reading_layout.rs"]
mod reading_layout;
use reading_layout::{Row, rows, sentence_rows, target_offset};
use std::{error::Error, hint::black_box, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("usage: row-map EPUB")?;
    let book = reader_epub::parse_epub(&std::fs::read(path)?)?;
    let chapter = book.chapters.first().ok_or("no chapters")?;
    let rows = rows(chapter);
    let old = || (0..chapter.sentences.len()).map(|index| {
        let target = target_offset(chapter, index)?;
        rows.iter().position(|row| match row {
            Row::Text { text, global_start, .. } => target >= *global_start && target < *global_start + text.len(),
            Row::Image(_) => false,
        })
    }).collect::<Vec<_>>();
    let expected = old();
    assert_eq!(expected, sentence_rows(chapter, &rows));
    let mut output = Vec::new();
    for round in 0..5 {
        let mut run_old = || { let started = Instant::now();
            let result = old(); assert_eq!(black_box(&result), &expected);
            output.push(serde_json::json!({"round":round,"method":"repeated_scan","ms":started.elapsed().as_secs_f64()*1000.})); };
        if round % 2 == 0 { run_old(); }
        let started = Instant::now();
        let result = sentence_rows(chapter, &rows);
        assert_eq!(black_box(&result), &expected);
        let elapsed = started.elapsed().as_secs_f64()*1000.;
        if round % 2 != 0 { run_old(); }
        output.push(serde_json::json!({"round":round,"method":"precompute","ms":elapsed}));
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"sentences":chapter.sentences.len(),"rows":rows.len(),"runs":output}))?);
    Ok(())
}
