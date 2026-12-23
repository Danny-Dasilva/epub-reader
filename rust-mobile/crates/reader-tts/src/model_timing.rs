//! Word timings from the durations a speech model already computes.
//!
//! Paradee and mesm-tts predict a whole number of frames for each phoneme and then
//! render exactly that many, so the predicted durations place every phoneme in
//! the PCM. The published graphs keep that tensor internal; naming it as an
//! output costs nothing and avoids running a separate acoustic aligner.
use crate::leokani::{WordTiming, is_grapheme_range};
use ort::session::Session;
use std::{ops::Range, path::Path};
use unicode_categories::UnicodeCategories;

/// Speech for one sentence. `words` holds byte ranges of the sentence and
/// sample ranges of `pcm`, both ordered and non-overlapping. It is empty when
/// nothing was spoken or the model did not report durations.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SpokenAudio {
    pub pcm: Vec<f32>,
    pub words: Vec<WordTiming>,
}

/// Phonemes for one whitespace-separated piece of normalized text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhonemePiece {
    pub phonemes: String,
    /// The displayed word it came from; None for free-standing punctuation.
    pub source: Option<Range<usize>>,
}

/// Name an internal tensor as an additional graph output.
///
/// Protobuf merges repeated occurrences of an embedded message, so appending a
/// `ModelProto` that holds only `graph.output = [name]` adds the output without
/// decoding or rewriting the model.
fn expose_output(mut model: Vec<u8>, tensor: &str) -> Vec<u8> {
    // Field number << 3 | 2 (length-delimited). Every length here is under
    // 128, so it is a one-byte varint.
    const VALUE_NAME: u8 = 1 << 3 | 2;
    const GRAPH_OUTPUT: u8 = 12 << 3 | 2;
    const MODEL_GRAPH: u8 = 7 << 3 | 2;
    let name = tensor.len() as u8;
    debug_assert!(name < 120);
    model.extend([MODEL_GRAPH, name + 4, GRAPH_OUTPUT, name + 2, VALUE_NAME, name]);
    model.extend(tensor.bytes());
    model
}

/// Open a graph with its duration tensor exposed. A graph without that tensor
/// still speaks; it only loses word timings.
pub(crate) fn load_session(path: &Path, tensor: &str) -> std::result::Result<Session, String> {
    let open = |bytes: Option<Vec<u8>>| -> ort::Result<Session> {
        let builder = Session::builder()?.with_intra_threads(1)?;
        match bytes { Some(bytes) => builder.commit_from_memory(&bytes), None => builder.commit_from_file(path) }
    };
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    open(Some(expose_output(bytes, tensor))).or_else(|_| open(None)).map_err(|error| error.to_string())
}

/// Narrow a source span to the word inside its punctuation. A span holding only
/// symbols ("&") is kept, since those are read aloud too.
pub(crate) fn word_source(text: &str, span: Range<usize>) -> Option<Range<usize>> {
    let slice = text.get(span.clone())?;
    let inside = |keep: fn(char) -> bool| -> Option<Range<usize>> {
        let start = slice.find(keep)?;
        let (last, c) = slice.char_indices().rfind(|&(_, c)| keep(c))?;
        Some(span.start + start..span.start + last + c.len_utf8())
    };
    let mut range = inside(|c| c.is_alphanumeric() || c.is_mark())
        .or_else(|| inside(|c| !c.is_whitespace() && !c.is_punctuation()))
        .or_else(|| inside(|c| !c.is_whitespace()))?;
    // Never highlight part of a visible character.
    while !is_grapheme_range(text, &range) {
        range.end += text[range.end..].chars().next()?.len_utf8();
    }
    Some(range)
}

/// One model input: phonemes joined by spaces, remembering which tokens belong
/// to which displayed word. Both models use one token per character between a
/// leading and a trailing pad.
#[derive(Default)]
pub(crate) struct Utterance {
    pub phonemes: String,
    characters: usize,
    /// Token range and source range.
    pub words: Vec<(Range<usize>, Range<usize>)>,
}

impl Utterance {
    pub fn characters(&self) -> usize { self.characters }

    pub fn push(&mut self, text: &str, piece: &PhonemePiece) {
        // Token 0 is the leading pad, so this is the joining space, if any.
        let joint = self.characters + 1;
        if !self.phonemes.is_empty() { self.phonemes.push(' '); self.characters += 1; }
        let first = self.characters + 1;
        self.phonemes.push_str(&piece.phonemes);
        self.characters += piece.phonemes.chars().count();
        let Some(source) = piece.source.clone() else { return; };
        // The sentence's closing pause is not part of its last word.
        let sounded = |c: char| !c.is_whitespace() && !";:,.!?—…\"“”()".contains(c);
        let Some(start) = piece.phonemes.chars().position(sounded) else { return; };
        let end = piece.phonemes.chars().enumerate().filter(|&(_, c)| sounded(c)).last().map_or(start, |(at, _)| at);
        let tokens = first + start..first + end + 1;
        if let Some((previous_tokens, previous)) = self.words.last_mut() {
            // "1969" is read as several words but displayed as one, and a sign
            // belongs with the number it touches ("5%").
            let symbol = |range: &Range<usize>| !text[range.clone()].chars().any(char::is_alphanumeric);
            if source.start < previous.end || source.start == previous.end && (symbol(&source) || symbol(previous)) {
                previous.end = previous.end.max(source.end);
                previous_tokens.end = tokens.end;
                return;
            }
            // Within a sentence each word lasts until the next one, or its
            // highlight would blink off at every space. The space itself
            // carries the onset of the word that follows it.
            previous_tokens.end = joint;
            self.words.push((joint..tokens.end, source));
            return;
        }
        self.words.push((tokens, source));
    }
}

/// Running sample position of every token boundary.
pub(crate) struct Boundaries { samples: Vec<usize>, hop: usize }

impl Boundaries {
    pub fn new(hop: usize) -> Self { Self { samples: vec![0], hop } }

    /// Append durations in frames; false (and unchanged) if one is implausible.
    pub fn extend(&mut self, frames: &[i64]) -> bool {
        let known = self.samples.len();
        let mut end = self.end();
        for &count in frames {
            if !(0..=10_000).contains(&count) { self.samples.truncate(known); return false; }
            end += count as usize * self.hop;
            self.samples.push(end);
        }
        true
    }

    /// Samples covered by all tokens so far.
    pub fn end(&self) -> usize { self.samples.last().copied().unwrap_or(0) }

    /// Where a token range sounds, or None until all of it has been timed.
    pub fn span(&self, tokens: &Range<usize>) -> Option<Range<usize>> {
        Some(*self.samples.get(tokens.start)?..*self.samples.get(tokens.end)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(phonemes: &str, source: Range<usize>) -> PhonemePiece {
        PhonemePiece { phonemes: phonemes.into(), source: Some(source) }
    }

    #[test]
    fn appended_output_is_a_nested_protobuf_message() {
        assert_eq!(expose_output(vec![9], "/ab"), [9, 0x3a, 7, 0x62, 5, 0x0a, 3, b'/', b'a', b'b']);
    }

    #[test]
    fn sources_are_trimmed_to_whole_visible_words() {
        for (text, word) in [("“Hello,”", "Hello"), ("(don’t)", "don’t"), ("&", "&"), ("$5.", "5"), ("cafe\u{301}!", "cafe\u{301}")] {
            assert_eq!(word_source(text, 0..text.len()).map(|range| &text[range]), Some(word), "{text}");
        }
        assert_eq!(word_source("  ", 0..2), None);
    }

    #[test]
    fn tokens_skip_punctuation_and_join_shared_sources() {
        let text = "In 1969, 5% won.";
        let mut line = Utterance::default();
        for piece in [piece("ɪn", 0..2), piece("nˈI", 3..7), piece("sˈɪ,", 3..7), PhonemePiece { phonemes: "—".into(), source: None },
            piece("fˈI", 9..10), piece("pˈɜ", 10..11), piece("wˈʌn.", 12..15)] { line.push(text, &piece); }
        assert_eq!(line.phonemes, "ɪn nˈI sˈɪ, — fˈI pˈɜ wˈʌn.");
        assert_eq!(line.characters(), line.phonemes.chars().count());
        let tokens: Vec<char> = std::iter::once('_').chain(line.phonemes.chars()).collect();
        let spoken: Vec<(String, &str)> = line.words.iter()
            .map(|(tokens_of, source)| (tokens[tokens_of.clone()].iter().collect(), &text[source.clone()])).collect();
        assert_eq!(spoken, [("ɪn".into(), "In"), (" nˈI sˈɪ, —".into(), "1969"), (" fˈI pˈɜ".into(), "5%"), (" wˈʌn".into(), "won")]);
    }

    #[test]
    fn boundaries_accumulate_and_reject_corrupt_durations() {
        let mut boundaries = Boundaries::new(300);
        assert!(boundaries.extend(&[2, 3]));
        assert_eq!(boundaries.span(&(1..2)), Some(600..1500));
        assert_eq!(boundaries.span(&(1..3)), None);
        assert!(!boundaries.extend(&[1, -1]));
        assert_eq!(boundaries.end(), 1500);
    }
}
