//! Browser-facing Rust EPUB and search core. Text offsets are UTF-8 bytes.
use reader_epub::Book;
use reader_search::SearchIndex;
use reader_audio::ctc_preprocess::preprocess_24khz as preprocess_ctc_24khz;
use wasm_bindgen::prelude::*;

// Compile the same source-provenance implementation as the native TTS crate.
// This avoids a separate browser rewrite table drifting from Phonon's pinned
// normalizer. Source intervals are UTF-8 byte offsets, not JS string indexes.
#[path = "../../reader-tts/src/transcript.rs"]
mod transcript;
#[path = "../../reader-tts/src/paradee_frontend.rs"]
mod paradee_frontend;
#[path = "../../reader-tts/src/spoken_forms.rs"]
mod spoken_forms;

/// Return normalized spoken words with UTF-8 byte ranges in the original text.
/// Ambiguous rewrites return an error rather than guessed source ranges.
#[wasm_bindgen]
pub fn phonon_transcript_json(text: &str) -> Result<String, JsValue> {
    let words = transcript::normalize_with_source_ranges(text)
        .map_err(|error| JsValue::from_str(&error))?;
    Ok(transcript_json(words))
}

#[wasm_bindgen]
pub fn paradee_normalized_text(text: &str) -> Result<String, JsValue> {
    if paradee_frontend::is_nonverbal(text) { return Ok(String::new()); }
    paradee_frontend::normalize_text(text).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub fn paradee_transcript_json(text: &str) -> Result<String, JsValue> {
    paradee_frontend::spoken_words(text).map(transcript_json)
        .map_err(|error| JsValue::from_str(&error.to_string()))
}

fn transcript_json(words: Vec<transcript::SpokenWord>) -> String {
    serde_json::Value::Array(words.into_iter().map(|word| serde_json::json!({
        "spoken": word.spoken, "source": [word.source.start, word.source.end],
    })).collect()).to_string()
}

/// Returns the model input, not word boundaries or audio for playback.
#[wasm_bindgen]
pub fn ctc_preprocess_24khz(pcm: &[f32]) -> Result<Vec<f32>, JsValue> {
    preprocess_ctc_24khz(pcm).map_err(JsValue::from_str)
}

/// Return the visual endpoint for a complete Leokani final-word mark.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn terminal_highlight_end(pcm: &js_sys::Float32Array, start: u32, end: u32, rate: u32) -> u32 {
    reader_audio::terminal_highlight::terminal_highlight_end_with(
        pcm.length() as usize, u64::from(start)..u64::from(end), rate,
        |range| pcm.subarray(range.start as u32, range.end as u32).to_vec(),
    ) as u32
}

fn ctc_frames(scores: &[f32], vocab: usize, tokens: &[u32], blank: u32) -> Result<Vec<(usize, usize)>, String> {
    if vocab == 0 || scores.len() % vocab != 0 {
        return Err("invalid CTC vocabulary size or score shape".into());
    }
    let tokens: Vec<usize> = tokens.iter().map(|&token| token as usize).collect();
    reader_audio::alignment::align_ctc(scores, scores.len() / vocab, vocab, &tokens, blank as usize)
        .map(|spans| spans.into_iter().map(|span| (span.start_frame, span.end_frame)).collect())
        .map_err(str::to_owned)
}

/// Decode row-major CTC logits to half-open token-frame intervals. This does
/// not perform audio inference, transcript normalization or source mapping.
#[wasm_bindgen]
pub fn ctc_align_json(scores: &[f32], vocab: usize, tokens: &[u32], blank: u32) -> Result<String, JsValue> {
    let frames = ctc_frames(scores, vocab, tokens, blank).map_err(|error| JsValue::from_str(&error))?;
    serde_json::to_string(&frames).map_err(|error| JsValue::from_str(&error.to_string()))
}

#[wasm_bindgen]
pub struct WebBook {
    book: Book,
    search: SearchIndex,
}

fn search_match_json(m: reader_search::Match) -> serde_json::Value {
    serde_json::json!({
        "chapterIndex": m.chapter_index, "sentenceIndex": m.sentence_index,
        "sentenceId": m.sentence_id, "pageNumber": m.page_number,
        "byteStart": m.bytes.start, "byteEnd": m.bytes.end,
    })
}

#[wasm_bindgen]
impl WebBook {
    /// Parse local EPUB bytes. Call from a Web Worker for large books.
    #[wasm_bindgen(constructor)]
    pub fn open(bytes: &[u8]) -> Result<WebBook, JsValue> {
        let book = reader_epub::parse_epub(bytes).map_err(|e| JsValue::from_str(&e))?;
        let search = SearchIndex::new(&book);
        Ok(Self { book, search })
    }

    /// Versioned clients must convert UTF-8 offsets before indexing JS strings.
    pub fn document_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.book).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn pagination_json(&self) -> String {
        let (total, chapters) = self.search.pagination_runs();
        serde_json::json!({ "total": total, "chapters": chapters }).to_string()
    }

    pub fn migrate_heading_title_position(&self, chapter: usize, sentence: usize) -> usize {
        self.migrate_title_position(chapter, sentence, None)
    }

    pub fn migrate_title_position(&self, chapter: usize, sentence: usize, previous_title: Option<String>) -> usize {
        self.book.chapters.get(chapter).map_or(sentence, |item| {
            if let Some(title) = previous_title {
                reader_epub::migrate_filename_title_position(item, &title, sentence)
            } else {
                reader_epub::migrate_heading_title_position(item, chapter, sentence)
            }
        })
    }

    pub fn search_json(&self, query: &str, limit: usize) -> String {
        let results = self.search.search(query, limit.min(500));
        serde_json::Value::Array(results.into_iter().map(search_match_json).collect()).to_string()
    }

    /// Return a bounded result page and the full number of source matches.
    pub fn search_with_total_json(&self, query: &str, limit: usize) -> String {
        let (results, total) = self.search.search_with_total(query, limit.min(500));
        serde_json::json!({"results": results.into_iter().map(search_match_json).collect::<Vec<_>>(), "total": total}).to_string()
    }

    /// Read a bounded page when the caller already has a total for this book and query.
    pub fn search_page_json(&self, query: &str, start: usize, limit: usize) -> String {
        let results = self.search.search_page_cancellable(query, start, limit.min(500), || true).unwrap();
        serde_json::Value::Array(results.into_iter().map(search_match_json).collect()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{ctc_frames, preprocess_ctc_24khz};

    #[test]
    fn search_reports_total_beyond_the_returned_page() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "needle ".repeat(80);
        let search = reader_search::SearchIndex::new(&book);
        let web = super::WebBook { book, search };
        let result: serde_json::Value = serde_json::from_str(&web.search_with_total_json("needle", 50)).unwrap();
        assert_eq!(result["total"], 80);
        assert_eq!(result["results"].as_array().unwrap().len(), 50);
        assert_eq!(result["results"][0]["pageNumber"], 1);
        assert_eq!(result["results"][0]["byteStart"], 0);
        assert_eq!(result["results"][0]["byteEnd"], 6);
        let page: serde_json::Value = serde_json::from_str(&web.search_page_json("needle", 50, 50)).unwrap();
        assert_eq!(page.as_array().unwrap().len(), 30);
        assert_eq!(page[0]["byteStart"], 350);
    }

    #[test]
    fn preprocessing_matches_native_reference_for_both_phases_and_edges() {
        let bytes = include_bytes!("../tests/fixtures/native-preprocess.f32");
        let expected: Vec<f32> = bytes.chunks_exact(4).map(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]])).collect();
        let mut offset = 0;
        for len in [600usize, 601, 1537] {
            let pcm: Vec<f32> = (0..len).map(|i| ((i * 37 % 101) as f32 - 50.) / 64.).collect();
            let actual = preprocess_ctc_24khz(&pcm).unwrap();
            assert_eq!(actual.len(), len * 2 / 3);
            for (a, b) in actual.iter().zip(&expected[offset..offset + actual.len()]) {
                assert!((a - b).abs() < 2e-6, "actual {a}, native {b}");
            }
            offset += actual.len();
        }
        assert_eq!(offset, expected.len());
    }

    #[test]
    fn preprocessing_rejects_invalid_duration_nonfinite_and_silence() {
        assert!(preprocess_ctc_24khz(&vec![0.1; 599]).is_err());
        assert!(preprocess_ctc_24khz(&vec![0.1; 480_001]).is_err());
        assert!(preprocess_ctc_24khz(&vec![0.1; 600]).is_err());
        let mut pcm = vec![0.1; 600];
        pcm[3] = f32::NAN;
        assert!(preprocess_ctc_24khz(&pcm).is_err());
    }

    #[test]
    fn ctc_frames_use_half_open_intervals_and_reject_invalid_shapes() {
        // 0 is blank, 1 and 2 are transcript tokens.
        let scores = [0., 5., 0., 5., 0., 0., 0., 0., 5.];
        assert_eq!(ctc_frames(&scores, 3, &[1, 2], 0).unwrap(), [(0, 1), (2, 3)]);
        assert!(ctc_frames(&scores, 0, &[1], 0).is_err());
        assert!(ctc_frames(&scores[..8], 3, &[1], 0).is_err());
        assert!(ctc_frames(&scores, 3, &[3], 0).is_err());
        assert!(ctc_frames(&[f32::NAN, 0., 1.], 3, &[1], 0).is_err());
    }
}
