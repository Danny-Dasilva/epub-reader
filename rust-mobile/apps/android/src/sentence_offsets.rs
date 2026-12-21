//! Chapter sentence offsets in the same single-space-joined coordinates as audio.
use std::ops::Range;

pub fn starts(lengths: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let mut next = 0usize;
    lengths.into_iter().map(|length| {
        let start = next;
        next = next.saturating_add(length).saturating_add(1);
        start
    }).collect()
}

pub fn range(starts: &[usize], index: usize, length: usize) -> Option<Range<usize>> {
    let start = *starts.get(index)?;
    Some(start..start.checked_add(length)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn joined_offsets_include_hidden_titles_and_utf8_byte_lengths() {
        let sentences = ["Café.", "Café.", "שלום!", "Done."];
        let offsets = starts(sentences.iter().map(|text| text.len()));
        let joined = sentences.join(" ");
        for (index, text) in sentences.iter().enumerate() {
            let range = range(&offsets, index, text.len()).unwrap();
            assert_eq!(&joined[range], *text);
        }
        assert_eq!(offsets[1], sentences[0].len() + 1);
        assert_eq!(range(&offsets, sentences.len(), 1), None);
    }
    #[test]
    fn range_rejects_overflow() {
        assert_eq!(range(&[usize::MAX], 0, 1), None);
    }
}
