//! Decides whether narration goes on after a sentence could not be spoken.

/// This many failures without a spoken sentence between them mean that the
/// voice itself is broken, not the text.
pub const MAX_IN_A_ROW: usize = 3;
pub const WARNING: &str = "This sentence could not be spoken.";

/// Failures of the voice or its files. No other sentence would succeed.
const VOICE_ERRORS: [&str; 16] = [
    "was not loaded", "lock poisoned", "eSpeak NG", "speech model did not return", "number vocabulary missing",
    "missing duration output", "missing waveform", "missing mesm-tts waveform", "missing Paradee waveform",
    "Missing Kale waveform", "Could not allocate", "invalid generation speed", "invalid Paradee speed",
    "invalid mesm-tts speed", "invalid Sky stream parameters", "speed must be positive",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Skip, Stop }

/// Failed sentences since the last spoken one, by position in the narration.
#[derive(Default)]
pub struct Failures { last: Option<usize>, in_a_row: usize }

impl Failures {
    /// A gap between two failed positions is a spoken sentence, so successes
    /// need no call of their own.
    pub fn failed(&mut self, position: usize, error: &str) -> Action {
        let follows = self.last.is_some_and(|last| last.checked_add(1) == Some(position));
        self.in_a_row = if follows { self.in_a_row + 1 } else { 1 };
        self.last = Some(position);
        if self.in_a_row >= MAX_IN_A_ROW || VOICE_ERRORS.iter().any(|known| error.contains(known)) {
            Action::Stop
        } else {
            Action::Skip
        }
    }
}

/// Silence played in place of the sentence. It passes through the queue as
/// ordinary audio, so the clock, progress and chapter changes need no
/// special case.
pub fn pause(rate: u32) -> Vec<f32> { vec![0.; (rate as usize * 3 / 10).max(1)] }

/// Catch unusable audio while it still belongs to one sentence. Further on it
/// ends the session.
pub fn check_audio(pcm: &[f32]) -> Result<(), &'static str> {
    if pcm.is_empty() { return Err("Speech synthesis produced no audio"); }
    if pcm.iter().any(|sample| !sample.is_finite()) { return Err("Speech synthesis produced invalid audio"); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_or_two_failed_sentences_are_skipped_and_the_third_stops() {
        let mut failures = Failures::default();
        assert_eq!(failures.failed(4, "mesm-tts input is too long"), Action::Skip);
        assert_eq!(failures.failed(5, "invalid mesm-tts waveform"), Action::Skip);
        assert_eq!(failures.failed(6, "word exceeds Paradee token limit"), Action::Stop);
    }

    #[test]
    fn a_spoken_sentence_starts_the_count_again() {
        let mut failures = Failures::default();
        for position in [0, 1, 3, 4, 6, 7, 20] {
            assert_eq!(failures.failed(position, "no pronounceable text"), Action::Skip, "position {position}");
        }
        assert_eq!(failures.failed(21, "no phonemes"), Action::Skip);
        assert_eq!(failures.failed(22, "no phonemes"), Action::Stop);
    }

    #[test]
    fn a_broken_voice_stops_at_the_first_sentence() {
        for error in ["Paradee decoder was not loaded", "espeak lock poisoned", "Sky synthesis failed: invalid Sky stream parameters",
            "eSpeak NG en-us voice unavailable", "Could not allocate speech audio buffer", "missing mesm-tts waveform"] {
            assert_eq!(Failures::default().failed(0, error), Action::Stop, "{error}");
        }
    }

    #[test]
    fn the_pause_is_short_silence_that_passes_the_audio_check() {
        for rate in [22_050, 24_000, 44_100] {
            let pause = pause(rate);
            assert_eq!(pause.len(), rate as usize * 3 / 10);
            assert!(pause.iter().all(|&sample| sample == 0.));
            assert!(check_audio(&pause).is_ok());
        }
        assert!(!pause(1).is_empty());
    }

    #[test]
    fn empty_and_non_finite_audio_is_rejected() {
        assert!(check_audio(&[]).is_err());
        assert!(check_audio(&[0., f32::NAN]).is_err());
        assert!(check_audio(&[f32::INFINITY]).is_err());
        assert!(check_audio(&[0.5, -0.5]).is_ok());
    }
}
