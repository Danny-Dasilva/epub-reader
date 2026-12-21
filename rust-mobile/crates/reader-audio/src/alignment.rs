//! CTC forced alignment of known tokens to acoustic-model frame logits.
//!
//! This module does not run an acoustic model. Its caller must provide the
//! frame scores from a compatible CTC model and a reversible text tokenizer.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenSpan {
    pub token: usize,
    pub start_frame: usize,
    pub end_frame: usize,
}

/// Source byte range for each acoustic-model token. Separator tokens have no
/// word range. Repeating the same range groups its tokens into one word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRange {
    pub start: usize,
    pub end: usize,
}

/// Convert aligned tokens into displayed word intervals on the output sample
/// timeline. The supplied text mapping must come from the *same* normalizer and
/// tokenizer that produced the acoustic-model transcript.
pub fn word_ranges(
    sentence_id: &str,
    text: &str,
    tokens: &[TokenSpan],
    sources: &[Option<TextRange>],
    acoustic_hop: u32,
    acoustic_rate: u32,
    output_rate: u32,
    output_offset: u64,
) -> Result<Vec<crate::WordRange>, &'static str> {
    if tokens.len() != sources.len() || acoustic_hop == 0 || acoustic_rate == 0 || output_rate == 0
    {
        return Err("invalid token mapping or sample rate");
    }
    let convert = |frame: usize| -> Result<u64, &'static str> {
        let output = (frame as u128)
            .checked_mul(acoustic_hop as u128)
            .and_then(|n| n.checked_mul(output_rate as u128))
            .ok_or("timestamp overflow")?
            / acoustic_rate as u128;
        let output = u64::try_from(output).map_err(|_| "timestamp overflow")?;
        output_offset
            .checked_add(output)
            .ok_or("timestamp overflow")
    };
    let mut words: Vec<crate::WordRange> = Vec::new();
    let mut last_frame = 0;
    for (span, source) in tokens.iter().zip(sources) {
        if span.start_frame >= span.end_frame || span.start_frame < last_frame {
            return Err("invalid acoustic token intervals");
        }
        last_frame = span.end_frame;
        let Some(source) = source else { continue };
        if source.start >= source.end
            || source.end > text.len()
            || !text.is_char_boundary(source.start)
            || !text.is_char_boundary(source.end)
        {
            return Err("invalid source text range");
        }
        let start_frame = convert(span.start_frame)?;
        let end_frame = convert(span.end_frame)?;
        if start_frame >= end_frame {
            return Err("token interval below output sample resolution");
        }
        if let Some(last) = words.last_mut() {
            if (last.text_start, last.text_end) == (source.start, source.end) {
                last.end_frame = end_frame;
                continue;
            }
            if source.start < last.text_end || start_frame < last.end_frame {
                return Err("unordered source or output range");
            }
        }
        words.push(crate::WordRange {
            sentence_id: sentence_id.to_owned(),
            text_start: source.start,
            text_end: source.end,
            start_frame,
            end_frame,
        });
    }
    Ok(words)
}

/// Align CTC log-probabilities (`frames` rows of `vocab` values) to known
/// non-blank token IDs. Returned spans are half-open acoustic-frame intervals.
///
/// Bounds cap backtrace allocation for malformed or unexpectedly large inputs.
pub fn align_ctc(
    scores: &[f32],
    frames: usize,
    vocab: usize,
    tokens: &[usize],
    blank: usize,
) -> Result<Vec<TokenSpan>, &'static str> {
    align_ctc_cancellable(scores, frames, vocab, tokens, blank, || false)
}

/// As `align_ctc`, with cooperative cancellation during validation, dynamic
/// programming and backtrace. Cancellation never returns partial intervals.
pub fn align_ctc_cancellable(
    scores: &[f32],
    frames: usize,
    vocab: usize,
    tokens: &[usize],
    blank: usize,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Vec<TokenSpan>, &'static str> {
    if cancelled() { return Err("alignment cancelled"); }
    if frames == 0
        || vocab == 0
        || blank >= vocab
        || tokens.is_empty()
        || frames.checked_mul(vocab) != Some(scores.len())
        || tokens.iter().any(|&t| t >= vocab || t == blank)
    {
        return Err("invalid CTC input");
    }
    // Each token needs at least one frame; adjacent equal tokens also need
    // a blank frame between them. Reject impossible transcripts before
    // scanning logits or allocating the dynamic-programming backtrace.
    let min_frames = tokens.len().checked_add(
        tokens.windows(2).filter(|pair| pair[0] == pair[1]).count(),
    ).ok_or("too many tokens")?;
    if min_frames > frames {
        return Err("transcript cannot be aligned to audio");
    }
    for chunk in scores.chunks(16_384) {
        if cancelled() { return Err("alignment cancelled"); }
        if chunk.iter().any(|x| x.is_nan() || *x == f32::INFINITY) {
            return Err("invalid CTC input");
        }
    }

    let states = tokens
        .len()
        .checked_mul(2)
        .and_then(|n| n.checked_add(1))
        .ok_or("too many tokens")?;
    let cells = frames.checked_mul(states).ok_or("alignment too large")?;
    if cells > 16_000_000 {
        return Err("alignment too large");
    }
    let label = |s: usize| if s % 2 == 0 { blank } else { tokens[s / 2] };
    let mut prev = vec![f32::NEG_INFINITY; states];
    let mut current = prev.clone();
    let mut back = vec![0u8; cells];
    prev[0] = scores[blank];
    prev[1] = scores[label(1)];
    for frame in 1..frames {
        if frame % 16 == 0 && cancelled() { return Err("alignment cancelled"); }
        current.fill(f32::NEG_INFINITY);
        for state in 0..states {
            if states > 4096 && state % 4096 == 0 && cancelled() {
                return Err("alignment cancelled");
            }
            let mut best = prev[state];
            let mut step = 0;
            if state > 0 && prev[state - 1] > best {
                best = prev[state - 1];
                step = 1;
            }
            if state > 1
                && label(state) != blank
                && label(state) != label(state - 2)
                && prev[state - 2] > best
            {
                best = prev[state - 2];
                step = 2;
            }
            current[state] = best + scores[frame * vocab + label(state)];
            back[frame * states + state] = step;
        }
        std::mem::swap(&mut prev, &mut current);
    }
    let mut state = if prev[states - 1] > prev[states - 2] {
        states - 1
    } else {
        states - 2
    };
    if !prev[state].is_finite() {
        return Err("transcript cannot be aligned to audio");
    }
    let mut spans: Vec<_> = tokens
        .iter()
        .map(|&token| TokenSpan {
            token,
            start_frame: frames,
            end_frame: 0,
        })
        .collect();
    for frame in (0..frames).rev() {
        if frame % 64 == 0 && cancelled() { return Err("alignment cancelled"); }
        if state % 2 == 1 {
            let span = &mut spans[state / 2];
            span.start_frame = span.start_frame.min(frame);
            span.end_frame = span.end_frame.max(frame + 1);
        }
        if frame > 0 {
            state -= back[frame * states + state] as usize;
        }
    }
    if spans.iter().any(|s| s.start_frame >= s.end_frame) {
        return Err("incomplete alignment");
    }
    if cancelled() { return Err("alignment cancelled"); }
    Ok(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellable_alignment_matches_and_stops_during_dynamic_programming() {
        let mut scores = vec![-9.; 128 * 2];
        for frame in 0..128 { scores[frame * 2 + usize::from(frame >= 20)] = 0.; }
        let expected = align_ctc(&scores, 128, 2, &[1], 0).unwrap();
        assert_eq!(align_ctc_cancellable(&scores, 128, 2, &[1], 0, || false).unwrap(), expected);
        let mut checks = 0;
        let stopped = align_ctc_cancellable(&scores, 128, 2, &[1], 0, || {
            checks += 1;
            checks >= 4
        });
        assert_eq!(stopped, Err("alignment cancelled"));
        assert_eq!(checks, 4);
        let mut backtrace_checks = 0;
        let stopped = align_ctc_cancellable(&scores, 128, 2, &[1], 0, || {
            backtrace_checks += 1;
            // Initial and score checks, then seven forward checkpoints; the
            // next check is in the backward pass.
            backtrace_checks == 10
        });
        assert_eq!(stopped, Err("alignment cancelled"));
        assert_eq!(backtrace_checks, 10);
    }

    #[test]
    fn cancellable_alignment_stops_while_validating_large_input() {
        let scores = vec![0.; 20_000];
        let mut checks = 0;
        let stopped = align_ctc_cancellable(&scores, 10_000, 2, &[1], 0, || {
            checks += 1;
            checks == 3
        });
        assert_eq!(stopped, Err("alignment cancelled"));
    }

    #[test]
    fn align_distinct_tokens_and_blank_gaps() {
        let s = [
            0., -9., -9., -9., 0., -9., -9., 0., -9., 0., -9., -9., -9., -9., 0.,
        ];
        let a = align_ctc(&s, 5, 3, &[1, 2], 0).unwrap();
        assert_eq!(
            a,
            [
                TokenSpan {
                    token: 1,
                    start_frame: 1,
                    end_frame: 3
                },
                TokenSpan {
                    token: 2,
                    start_frame: 4,
                    end_frame: 5
                }
            ]
        );
    }

    #[test]
    fn repeated_tokens_require_intervening_blank() {
        let s = [-9., 0., 0., -9., -9., 0.];
        let a = align_ctc(&s, 3, 2, &[1, 1], 0).unwrap();
        assert_eq!((a[0].start_frame, a[0].end_frame), (0, 1));
        assert_eq!((a[1].start_frame, a[1].end_frame), (2, 3));
        assert!(align_ctc(&s[..4], 2, 2, &[1, 1], 0).is_err());
    }

    #[test]
    fn impossible_transcripts_fail_before_scanning_logits() {
        // The equal labels require three frames, even though two different
        // labels can occupy two frames. A NaN in the logits would otherwise
        // produce the validation error, demonstrating the early exit.
        let impossible = [f32::NAN, 0., 0., 0.];
        assert_eq!(align_ctc(&impossible, 2, 2, &[1, 1], 0),
            Err("transcript cannot be aligned to audio"));
        let possible = [-9., 0., -9., -9., -9., 0.];
        assert!(align_ctc(&possible, 2, 3, &[1, 2], 0).is_ok());
    }

    #[test]
    fn validates_shapes_ids_and_nonfinite_scores() {
        assert!(align_ctc(&[0.], 2, 1, &[0], 0).is_err());
        assert!(align_ctc(&[0., f32::NAN], 1, 2, &[1], 0).is_err());
        assert!(align_ctc(&[0., 0.], 1, 2, &[2], 0).is_err());
    }

    #[test]
    fn maps_tokens_to_original_unicode_words_at_output_rate() {
        let spans = [
            TokenSpan {
                token: 1,
                start_frame: 1,
                end_frame: 2,
            },
            TokenSpan {
                token: 2,
                start_frame: 2,
                end_frame: 4,
            },
            TokenSpan {
                token: 3,
                start_frame: 5,
                end_frame: 7,
            },
        ];
        let a = Some(TextRange { start: 0, end: 5 }); // café: UTF-8 bytes
        let b = Some(TextRange { start: 6, end: 9 });
        let words =
            word_ranges("s", "café cat", &spans, &[a, a, b], 320, 16000, 48000, 100).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!((words[0].start_frame, words[0].end_frame), (1060, 3940));
        assert_eq!((words[1].start_frame, words[1].end_frame), (4900, 6820));
        assert!(
            word_ranges(
                "s",
                "café cat",
                &spans,
                &[Some(TextRange { start: 0, end: 4 }), a, b],
                320,
                16000,
                48000,
                0
            )
            .is_err()
        );
    }
}
