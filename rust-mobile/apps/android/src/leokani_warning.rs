//! Sentence-scoped warnings without suppressing available audio or highlights.

pub fn message(unsupported_phonemes: bool, incomplete_highlighting: bool) -> Option<&'static str> {
    match (unsupported_phonemes, incomplete_highlighting) {
        (false, false) => None,
        (false, true) => Some("Some words in this sentence cannot be highlighted."),
        (true, false) => Some("Some text in this sentence may not be spoken as expected."),
        (true, true) => Some("Some text in this sentence may not be spoken as expected, and some words cannot be highlighted."),
    }
}

#[cfg(test)]
mod tests {
    use super::message;
    #[test]
    fn combines_both_warnings_without_hiding_either() {
        assert_eq!(message(false, false), None);
        assert!(message(false, true).unwrap().contains("highlighted"));
        assert!(message(true, false).unwrap().contains("spoken"));
        let combined = message(true, true).unwrap();
        assert!(combined.contains("spoken") && combined.contains("highlighted"));
    }
}
