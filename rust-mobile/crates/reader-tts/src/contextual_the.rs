//! Narrow reconciliation of eSpeak's contextual definite article.
//! This compares phoneme strings; it does not establish acoustic boundaries.

pub(crate) fn matches(word: &str, alone: &str, contextual: &str, next: Option<&str>) -> bool {
    word.eq_ignore_ascii_case("the") && alone == "ðə" && matches!(contextual, "ðɪ" | "ði")
        && next.and_then(|group| group.trim_start_matches(['ˈ', 'ˌ']).chars().next())
            .is_some_and(|c| "aɑæɛeɪiɔoʊuʌəɜAIWYO".contains(c))
}

#[cfg(test)]
mod tests {
    use super::matches;
    #[test]
    fn recognizes_only_the_vowel_context() {
        assert!(matches("The", "ðə", "ðɪ", Some("ˈOʃən")));
        assert!(matches("the", "ðə", "ði", Some("ˌæpl")));
        assert!(!matches("the", "ðə", "ðɪ", Some("ɹˈOlz")));
        assert!(!matches("the", "ðə", "ðɪ", None));
        assert!(!matches("there", "ðə", "ðɪ", Some("ˈOʃən")));
        assert!(!matches("the", "ðə", "wrong", Some("ˈOʃən")));
    }
}
