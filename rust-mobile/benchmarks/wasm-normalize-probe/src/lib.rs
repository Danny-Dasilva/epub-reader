use wasm_bindgen::prelude::*;

#[path = "../../../crates/reader-tts/src/transcript.rs"]
mod transcript;

#[wasm_bindgen]
pub fn normalize(text: &str) -> String {
    ptts::preprocess::Normalize::for_lang(ptts::preprocess::Lang::En).apply(text).into_owned()
}

/// Probe the exact native mapper; this is not wired into the web reader.
#[wasm_bindgen]
pub fn map_json(text: &str) -> String {
    match transcript::normalize_with_source_ranges(text) {
        Ok(words) => serde_json::json!({"words": words.into_iter().map(|word| {
            serde_json::json!({"spoken": word.spoken, "source": [word.source.start, word.source.end]})
        }).collect::<Vec<_>>()}).to_string(),
        Err(error) => serde_json::json!({"error": error}).to_string(),
    }
}
