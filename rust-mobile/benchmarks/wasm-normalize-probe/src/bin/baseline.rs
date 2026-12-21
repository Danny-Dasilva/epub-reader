fn main() {
    let inputs = ["The lighthouse shines brightly.", "The code is 1 2 3, please.",
        "Ring +44 20 7946 0958.", "I have 12 cats.", "“Well-known,” she said.", "Café and tea.", "cafe\u{301} and tea"];
    let results: Vec<_> = inputs.iter().map(|text| serde_json::json!({
        "text": text,
        "normalized": wasm_normalize_probe::normalize(text),
        "mapping": serde_json::from_str::<serde_json::Value>(&wasm_normalize_probe::map_json(text)).unwrap()
    })).collect();
    println!("{}", serde_json::to_string(&results).unwrap());
}
