//! Narrow eSpeak reconciliation for the American-English flap in “it”.
//! This retains source provenance; it does not alter speech or prove timing.

pub(crate) fn matches(word: &str, alone: &str, contextual: &str, next: Option<&str>) -> bool {
    word.eq_ignore_ascii_case("it") && alone == "ɪt" && contextual == "ɪɾ"
        && next.and_then(|group| group.trim_start_matches(['ˈ', 'ˌ']).chars().next())
            .is_some_and(|c| "aɑæɛeɪiɔoʊuʌəɜAIWYO".contains(c))
}

#[cfg(test)]
mod tests {
    use super::matches;
    #[test]
    fn accepts_only_the_observed_vowel_context() {
        assert!(matches("It", "ɪt", "ɪɾ", Some("ɪz")));
        assert!(matches("it", "ɪt", "ɪɾ", Some("ˈOpənz")));
        assert!(!matches("it", "ɪt", "ɪɾ", Some("wʌz")));
        assert!(!matches("it", "ɪt", "ɪɾ", None));
        assert!(!matches("kit", "ɪt", "ɪɾ", Some("ɪz")));
        assert!(!matches("it", "ɪt", "ɪd", Some("ɪz")));
        assert!(!matches("IT", "ˌItˈi", "ɪɾ", Some("ɪz")));
    }
}
