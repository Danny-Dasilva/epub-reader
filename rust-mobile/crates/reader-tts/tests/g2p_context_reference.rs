//! Exact upstream G2P 1.3 piece_words comparison; explicit external assets.
use reader_tts::g2p_context::ContextG2p;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    text: String,
    phonemes: String,
    forms: Vec<String>,
    joins: Vec<bool>,
}

#[test]
#[ignore = "requires pinned Leokani G2P context model and ONNX Runtime"]
fn matches_upstream_context_outputs_and_word_ranges() {
    let dir = std::env::var("LEOKANI_G2P_DIR").expect("set LEOKANI_G2P_DIR");
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("fixtures/g2p_context_golden.json")).unwrap();
    let mut g2p = ContextG2p::load(dir).unwrap();
    for case in cases {
        let got = g2p
            .piece_words(&case.text)
            .unwrap_or_else(|e| panic!("{}: {e}", case.text));
        assert_eq!(got.phonemes, case.phonemes, "{}", case.text);
        let forms: Vec<_> = got
            .words
            .iter()
            .map(|w| got.phonemes[w.phonemes.clone()].to_string())
            .collect();
        assert_eq!(forms, case.forms, "{}", case.text);
        assert_eq!(
            got.words
                .iter()
                .map(|w| w.joined_to_next)
                .collect::<Vec<_>>(),
            case.joins,
            "{}",
            case.text
        );
        let sources: Vec<_> = got
            .words
            .iter()
            .map(|w| &case.text[w.source.clone()])
            .collect();
        assert_eq!(sources, case.text.split_whitespace().collect::<Vec<_>>());
    }
    assert!(g2p.piece_words("I have 100 cats").is_err());
    assert!(g2p.piece_words("Hello, friend").is_err());
}

#[derive(Deserialize)]
struct PhraseCase {
    text: String,
    phonemes: String,
}
#[test]
#[ignore = "requires pinned Leokani G2P context model and ONNX Runtime"]
fn matches_upstream_phrases_and_preserves_boundaries() {
    let dir = std::env::var("LEOKANI_G2P_DIR").expect("set LEOKANI_G2P_DIR");
    let mut g2p = ContextG2p::load(dir).unwrap();
    let cases: Vec<PhraseCase> =
        serde_json::from_str(include_str!("fixtures/g2p_phrase_golden.json")).unwrap();
    for case in cases {
        let result = g2p
            .phrase_words(&case.text)
            .unwrap_or_else(|e| panic!("{}: {e}", case.text));
        assert_eq!(result.phonemes, case.phonemes, "{}", case.text);
        for word in result.words {
            assert!(
                case.text.is_char_boundary(word.source.start)
                    && case.text.is_char_boundary(word.source.end)
            );
            assert!(!result.phonemes[word.phonemes].is_empty());
        }
    }
    for text in [
        "I have 100 cats.",
        "Dr. Smith arrived.",
        "I waited 3.5 hours.",
        "The train leaves at 7:45 AM.",
        "Prof. Lee arrived at noon.",
        "The U.S. government agreed.",
        "She wound the bandage around the wound.",
        "The bass player caught a bass.",
        "The tear in her dress made her shed a tear.",
    ] {
        assert!(
            g2p.phrase_words(text).is_err(),
            "unsupported case must fail closed: {text}"
        );
    }
}
