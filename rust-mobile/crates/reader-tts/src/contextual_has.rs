//! Reconcile the observed reduced eSpeak pronunciation of “has”.
//! This only affects source provenance; synthesized phonemes are unchanged.

pub(crate) fn matches(word: &str, alone: &str, contextual: &str) -> bool {
    word.eq_ignore_ascii_case("has") && alone == "hˈæz" && contextual == "həz"
}

#[cfg(test)]
mod tests {
    use super::matches;
    #[test]
    fn accepts_only_the_observed_reduction() {
        assert!(matches("Has", "hˈæz", "həz"));
        assert!(!matches("hash", "hˈæz", "həz"));
        assert!(!matches("has", "hˈæz", "hæz"));
        assert!(!matches("has", "həz", "həz"));
        assert!(!matches("has", "hˈæz", "həzə"));
    }
}
