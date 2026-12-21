//! Narrow reconciliation of reduced indefinite articles from eSpeak.
//! Source mapping only: the phoneme stream and synthesized speech stay intact.

pub(crate) fn matches(word: &str, alone: &str, contextual: &str, next: Option<&str>) -> bool {
    let Some(next) = next else { return false; };
    if word.eq_ignore_ascii_case("a") {
        return alone == "ˈA" && contextual == "ə"
            && next.trim_start_matches(['ˈ', 'ˌ']).chars().next().is_some_and(char::is_alphabetic);
    }
    word.eq_ignore_ascii_case("an") && alone == "æn" && contextual == "ən"
        && next.trim_start_matches(['ˈ', 'ˌ']).chars().next()
            .is_some_and(|c| "aɑæɛeɪiɔoʊuʌəɜAIWYO".contains(c))
}

#[cfg(test)]
mod tests {
    use super::matches;
    #[test]
    fn accepts_only_observed_reductions_with_following_speech() {
        assert!(matches("A", "ˈA", "ə", Some("kˈæt")));
        assert!(matches("an", "æn", "ən", Some("ˈæpᵊl")));
        assert!(!matches("a", "ˈA", "ə", None));
        assert!(!matches("a", "ˈA", "ə", Some(".")));
        assert!(!matches("an", "æn", "ən", Some("kˈæt")));
        assert!(!matches("an", "æn", "ən", None));
        assert!(!matches("at", "ˈA", "ə", Some("kˈæt")));
        assert!(!matches("a", "ˈA", "æ", Some("kˈæt")));
        assert!(!matches("an", "æn", "ənə", Some("ˈæpᵊl")));
    }
}
