//! Reconcile observed unstressed eSpeak pronunciations of “to”.
//! This changes source mapping only; the synthesized phonemes stay unchanged.

pub(crate) fn matches(word: &str, alone: &str, contextual: &str, next: Option<&str>) -> bool {
    let Some(first) = next.and_then(|group| group.trim_start_matches(['ˈ', 'ˌ']).chars().next()) else { return false; };
    word.eq_ignore_ascii_case("to") && alone == "tu" && match contextual {
        "tə" => first.is_alphabetic(),
        "tʊ" => "aɑæɛeɪiɔoʊuʌəɜAIWYO".contains(first),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn accepts_only_observed_reductions_followed_by_speech() {
        assert!(matches("to", "tu", "tə", Some("tˈu")));
        assert!(matches("To", "tu", "tʊ", Some("ˈit")));
        assert!(!matches("too", "tu", "tə", Some("tˈu")));
        assert!(!matches("to", "tʊ", "tə", Some("tˈu")));
        assert!(!matches("to", "tu", "ta", Some("tˈu")));
        assert!(!matches("to", "tu", "tʊ", Some("tˈu")));
        assert!(!matches("to", "tu", "tə", None));
        assert!(!matches("to", "tu", "tə", Some(",")));
    }
}
