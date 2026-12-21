//! Explicit opt-in planner for contextual TTS; no playback policy is implied.
use crate::leokani::{WordMapping, WordTiming};
use std::{error::Error, ops::Range};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Clone, Copy)]
pub struct Sentence<'a> {
    pub text: &'a str,
    pub source_start: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentenceSpan {
    pub chunk_bytes: Range<usize>,
    pub source_bytes: Range<usize>,
}
/// Frontend output for the exact candidate text passed to it. Word source
/// ranges must be UTF-8 byte offsets in that candidate, not document offsets.
#[derive(Debug, Clone)]
pub struct Measurement {
    pub phonemes: String,
    pub words: Option<Vec<WordMapping>>,
}
#[derive(Debug, Clone)]
pub struct Chunk {
    pub text: String,
    pub phonemes: String,
    pub token_count: usize,
    pub sentences: Vec<SentenceSpan>,
    pub words: Option<Vec<WordMapping>>,
}
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_sentences: usize,
    pub max_tokens: usize,
}

/// Greedily joins whole sentences, measuring the actual frontend output every
/// time. `count_tokens` must use the same vocabulary/tokenization as synthesis.
/// Each final chunk is already measured and never exceeds the token bound. A
/// single oversized or unpronounceable sentence returns an explicit error;
/// this function does not split words, silently drop them, or fabricate timing.
pub fn plan<F, C>(
    sentences: &[Sentence<'_>],
    limits: Limits,
    mut measure: F,
    count_tokens: C,
) -> Result<Vec<Chunk>>
where
    F: FnMut(&str) -> Result<Measurement>,
    C: Fn(&str) -> usize,
{
    if limits.max_sentences == 0 || limits.max_tokens == 0 {
        return Err("chunk limits must be positive".into());
    }
    let mut done = Vec::new();
    let mut current: Option<Chunk> = None;
    let mut previous_end = 0;
    for sentence in sentences {
        let trimmed = sentence.text.trim();
        if trimmed.is_empty() {
            return Err("empty sentence".into());
        }
        let leading = sentence.text.len() - sentence.text.trim_start().len();
        let source_start = sentence
            .source_start
            .checked_add(leading)
            .ok_or("source offset overflow")?;
        let source_end = source_start
            .checked_add(trimmed.len())
            .ok_or("source offset overflow")?;
        if source_start < previous_end {
            return Err("sentence source ranges overlap or are out of order".into());
        }
        previous_end = source_end;
        if current
            .as_ref()
            .is_some_and(|c| c.sentences.len() >= limits.max_sentences)
        {
            done.push(current.take().unwrap());
        }
        let mut text = current.as_ref().map(|c| c.text.clone()).unwrap_or_default();
        let mut spans = current
            .as_ref()
            .map(|c| c.sentences.clone())
            .unwrap_or_default();
        if !text.is_empty() {
            text.push(' ');
        }
        let begin = text.len();
        text.push_str(trimmed);
        spans.push(SentenceSpan {
            chunk_bytes: begin..text.len(),
            source_bytes: source_start..source_end,
        });
        let measured = measure(&text)?;
        let count = count_tokens(&measured.phonemes);
        if count == 0 {
            return Err("frontend produced no model tokens".into());
        }
        if count > limits.max_tokens {
            if let Some(previous) = current.take() {
                done.push(previous);
            } else {
                return Err("single sentence exceeds the model token limit".into());
            }
            text = trimmed.to_owned();
            spans = vec![SentenceSpan {
                chunk_bytes: 0..text.len(),
                source_bytes: source_start..source_end,
            }];
            let measured = measure(&text)?;
            let count = count_tokens(&measured.phonemes);
            if count == 0 || count > limits.max_tokens {
                return Err(
                    "single sentence exceeds the model token limit or is unpronounceable".into(),
                );
            }
            current = Some(build(text, spans, measured, count)?);
        } else {
            current = Some(build(text, spans, measured, count)?);
        }
    }
    if let Some(chunk) = current {
        done.push(chunk);
    }
    Ok(done)
}

/// Experimental policy: keep the first sentence independent so it can start
/// promptly, then allow subsequent sentences to share model context. This is
/// opt-in and does not establish that grouped speech sounds more natural.
/// Call separately for each chapter and after every seek; never carry model
/// context across a chapter boundary. A missing word mapping, oversized input,
/// or invalid range must be handled by the caller without invented timing.
pub fn plan_primed<F, C>(
    sentences: &[Sentence<'_>],
    limits: Limits,
    mut measure: F,
    count_tokens: C,
) -> Result<Vec<Chunk>>
where
    F: FnMut(&str) -> Result<Measurement>,
    C: Fn(&str) -> usize,
{
    if limits.max_sentences == 0 || limits.max_tokens == 0 {
        return Err("chunk limits must be positive".into());
    }
    let Some((first, remaining)) = sentences.split_first() else {
        return Ok(Vec::new());
    };
    let mut chunks = plan(
        std::slice::from_ref(first),
        Limits {
            max_sentences: 1,
            ..limits
        },
        &mut measure,
        &count_tokens,
    )?;
    chunks.extend(plan(remaining, limits, &mut measure, &count_tokens)?);
    if chunks.windows(2).any(|pair| {
        pair[0].sentences.last().unwrap().source_bytes.end > pair[1].sentences[0].source_bytes.start
    }) {
        return Err("sentence source ranges overlap or are out of order".into());
    }
    Ok(chunks)
}

/// One sentence's portion of the grouped audio, for progress tracking. A
/// transition is assigned to the first mapped word onset of the next sentence;
/// intervening silence belongs to the previous sentence. These are model
/// estimates, not independently verified acoustic sentence boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentencePlaybackRange {
    pub source_bytes: Range<usize>,
    pub samples: Range<usize>,
}

/// Map grouped audio back to original sentences without proportional timing.
/// All frontend source groups must have valid word timings, and every sentence
/// must contain at least one mapped word. If any timing is missing or unsafe,
/// return an error so the caller can use independent sentence synthesis.
pub fn sentence_playback_ranges(
    chunk: &Chunk,
    words: &[WordTiming],
    sample_count: usize,
) -> Result<Vec<SentencePlaybackRange>> {
    let mappings = chunk.words.as_ref().ok_or("word mapping unavailable")?;
    if sample_count == 0 || chunk.sentences.is_empty() || mappings.is_empty() {
        return Err("empty audio, sentence list, or word mapping".into());
    }
    let mut previous_end = 0;
    let mut previous_chunk_end = 0;
    for sentence in &chunk.sentences {
        if sentence.source_bytes.is_empty()
            || sentence.source_bytes.start < previous_end
            || sentence.chunk_bytes.is_empty()
            || sentence.chunk_bytes.start < previous_chunk_end
            || sentence.chunk_bytes.end > chunk.text.len()
            || !chunk.text.is_char_boundary(sentence.chunk_bytes.start)
            || !chunk.text.is_char_boundary(sentence.chunk_bytes.end)
            || sentence.source_bytes.len() != sentence.chunk_bytes.len()
        {
            return Err("invalid or unordered sentence range".into());
        }
        previous_end = sentence.source_bytes.end;
        previous_chunk_end = sentence.chunk_bytes.end;
    }
    let mut expected = Vec::<Range<usize>>::new();
    let mut previous_phoneme_end = 0;
    for mapping in mappings {
        if mapping.source_bytes.is_empty()
            || mapping.phoneme_bytes.is_empty()
            || mapping.phoneme_bytes.start < previous_phoneme_end
            || mapping.phoneme_bytes.end > chunk.phonemes.len()
            || !chunk.phonemes.is_char_boundary(mapping.phoneme_bytes.start)
            || !chunk.phonemes.is_char_boundary(mapping.phoneme_bytes.end)
            || expected.last().is_some_and(|last| {
                *last != mapping.source_bytes && mapping.source_bytes.start < last.end
            })
        {
            return Err("invalid or unordered frontend mapping".into());
        }
        previous_phoneme_end = mapping.phoneme_bytes.end;
        if expected.last() != Some(&mapping.source_bytes) {
            expected.push(mapping.source_bytes.clone());
        }
    }
    if expected.len() != words.len()
        || expected
            .iter()
            .zip(words)
            .any(|(source, word)| source != &word.source_bytes)
    {
        return Err("missing or mismatched word timing".into());
    }
    let mut first_word = vec![None; chunk.sentences.len()];
    let mut prior_sample_end = 0;
    let mut prior_source_end = 0;
    for word in words {
        if word.source_bytes.is_empty()
            || word.source_bytes.start < prior_source_end
            || word.samples.is_empty()
            || word.samples.start < prior_sample_end
            || word.samples.end > sample_count
        {
            return Err("invalid or unordered word timing".into());
        }
        prior_source_end = word.source_bytes.end;
        prior_sample_end = word.samples.end;
        let owner = chunk
            .sentences
            .iter()
            .position(|sentence| {
                sentence.source_bytes.start <= word.source_bytes.start
                    && word.source_bytes.end <= sentence.source_bytes.end
            })
            .ok_or("word crosses a sentence boundary")?;
        if first_word[owner].is_none() {
            first_word[owner] = Some(word.samples.start);
        }
    }
    let mut boundaries = vec![0];
    for first in first_word.iter().skip(1) {
        let start = first.ok_or("sentence has no mapped words")?;
        if start <= *boundaries.last().unwrap() || start >= sample_count {
            return Err("invalid sentence transition".into());
        }
        boundaries.push(start);
    }
    if first_word[0].is_none() {
        return Err("sentence has no mapped words".into());
    }
    boundaries.push(sample_count);
    Ok(chunk
        .sentences
        .iter()
        .zip(boundaries.windows(2))
        .map(|(sentence, pair)| SentencePlaybackRange {
            source_bytes: sentence.source_bytes.clone(),
            samples: pair[0]..pair[1],
        })
        .collect())
}
fn build(
    text: String,
    sentences: Vec<SentenceSpan>,
    measured: Measurement,
    token_count: usize,
) -> Result<Chunk> {
    let words = measured
        .words
        .map(|words| -> Result<Vec<WordMapping>> {
            words
                .into_iter()
                .map(|mut word| {
                    if word.source_bytes.is_empty()
                        || word.source_bytes.end > text.len()
                        || !text.is_char_boundary(word.source_bytes.start)
                        || !text.is_char_boundary(word.source_bytes.end)
                        || word.phoneme_bytes.is_empty()
                        || word.phoneme_bytes.end > measured.phonemes.len()
                        || !measured.phonemes.is_char_boundary(word.phoneme_bytes.start)
                        || !measured.phonemes.is_char_boundary(word.phoneme_bytes.end)
                    {
                        return Err("frontend word range is invalid".into());
                    }
                    let owner = sentences
                        .iter()
                        .find(|s| {
                            s.chunk_bytes.start <= word.source_bytes.start
                                && word.source_bytes.end <= s.chunk_bytes.end
                        })
                        .ok_or("frontend word crosses sentence boundary")?;
                    word.source_bytes = owner.source_bytes.start + word.source_bytes.start
                        - owner.chunk_bytes.start
                        ..owner.source_bytes.start + word.source_bytes.end
                            - owner.chunk_bytes.start;
                    Ok(word)
                })
                .collect()
        })
        .transpose()?;
    Ok(Chunk {
        text,
        phonemes: measured.phonemes,
        token_count,
        sentences,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fake(text: &str) -> Result<Measurement> {
        let words = text
            .split_whitespace()
            .scan(0, |cursor, word| {
                let off = text[*cursor..].find(word).unwrap() + *cursor;
                *cursor = off + word.len();
                Some(WordMapping {
                    source_bytes: off..*cursor,
                    phoneme_bytes: off..*cursor,
                })
            })
            .collect();
        Ok(Measurement {
            phonemes: text.into(),
            words: Some(words),
        })
    }
    #[test]
    fn splits_on_actual_tokens_and_preserves_original_source_offsets() {
        let sentences = [
            Sentence {
                text: "α one.",
                source_start: 10,
            },
            Sentence {
                text: "two.",
                source_start: 18,
            },
            Sentence {
                text: "three.",
                source_start: 30,
            },
        ];
        let chunks = plan(
            &sentences,
            Limits {
                max_sentences: 3,
                max_tokens: 12,
            },
            fake,
            |s| s.chars().count(),
        )
        .unwrap();
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].text, "α one. two.");
        assert_eq!(chunks[0].words.as_ref().unwrap()[0].source_bytes, 10..12);
        assert_eq!(chunks[0].words.as_ref().unwrap()[2].source_bytes, 18..22);
        assert_eq!(chunks[1].words.as_ref().unwrap()[0].source_bytes, 30..36);
        assert!(chunks.iter().all(|chunk| chunk.token_count <= 12));
    }
    #[test]
    fn refuses_single_oversized_or_overlapping_sentences() {
        assert!(
            plan(
                &[Sentence {
                    text: "too long",
                    source_start: 0
                }],
                Limits {
                    max_sentences: 2,
                    max_tokens: 2
                },
                fake,
                |s| s.chars().count()
            )
            .is_err()
        );
        assert!(
            plan(
                &[
                    Sentence {
                        text: "one",
                        source_start: 0
                    },
                    Sentence {
                        text: "two",
                        source_start: 2
                    }
                ],
                Limits {
                    max_sentences: 2,
                    max_tokens: 20
                },
                fake,
                |s| s.chars().count()
            )
            .is_err()
        );
    }
    #[test]
    fn refuses_word_ranges_that_cross_sentence_boundaries() {
        let bad = |text: &str| -> Result<Measurement> {
            Ok(Measurement {
                phonemes: text.into(),
                words: Some(vec![WordMapping {
                    source_bytes: 0..text.len(),
                    phoneme_bytes: 0..text.len(),
                }]),
            })
        };
        assert!(
            plan(
                &[
                    Sentence {
                        text: "one",
                        source_start: 0
                    },
                    Sentence {
                        text: "two",
                        source_start: 4
                    }
                ],
                Limits {
                    max_sentences: 2,
                    max_tokens: 20
                },
                bad,
                |s| s.len()
            )
            .is_err()
        );
    }

    #[test]
    fn primed_policy_starts_quickly_then_groups_and_keeps_offsets() {
        let sentences = [
            Sentence {
                text: "  α one. ",
                source_start: 100,
            },
            Sentence {
                text: "two.",
                source_start: 120,
            },
            Sentence {
                text: "three.",
                source_start: 140,
            },
            Sentence {
                text: "four.",
                source_start: 160,
            },
        ];
        let chunks = plan_primed(
            &sentences,
            Limits {
                max_sentences: 2,
                max_tokens: 30,
            },
            fake,
            |s| s.chars().count(),
        )
        .unwrap();
        assert_eq!(
            chunks.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
            ["α one.", "two. three.", "four."]
        );
        assert_eq!(chunks[0].sentences[0].source_bytes, 102..109);
        assert_eq!(chunks[1].words.as_ref().unwrap()[0].source_bytes, 120..124);
        assert_eq!(chunks[1].words.as_ref().unwrap()[1].source_bytes, 140..146);
        let overlap = [
            Sentence {
                text: "first",
                source_start: 0,
            },
            Sentence {
                text: "next",
                source_start: 2,
            },
        ];
        assert!(
            plan_primed(
                &overlap,
                Limits {
                    max_sentences: 2,
                    max_tokens: 30
                },
                fake,
                str::len
            )
            .is_err()
        );
        assert!(
            plan_primed(
                &[],
                Limits {
                    max_sentences: 0,
                    max_tokens: 1
                },
                fake,
                str::len
            )
            .is_err()
        );
    }

    #[test]
    fn grouped_sentence_progress_uses_only_complete_mapped_word_onsets() {
        let chunks = plan_primed(
            &[
                Sentence {
                    text: "Intro.",
                    source_start: 0,
                },
                Sentence {
                    text: "Hello there.",
                    source_start: 20,
                },
                Sentence {
                    text: "Next line.",
                    source_start: 50,
                },
            ],
            Limits {
                max_sentences: 2,
                max_tokens: 80,
            },
            fake,
            str::len,
        )
        .unwrap();
        let grouped = &chunks[1];
        let words = grouped
            .words
            .as_ref()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, word)| WordTiming {
                source_bytes: word.source_bytes.clone(),
                samples: (i * 100 + 20)..(i * 100 + 80),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            sentence_playback_ranges(grouped, &words, 500).unwrap(),
            [
                SentencePlaybackRange {
                    source_bytes: 20..32,
                    samples: 0..220
                },
                SentencePlaybackRange {
                    source_bytes: 50..60,
                    samples: 220..500
                },
            ]
        );
        assert!(sentence_playback_ranges(grouped, &words[1..], 500).is_err());
        let mut out_of_order = words.clone();
        out_of_order[2].samples = 10..50;
        assert!(sentence_playback_ranges(grouped, &out_of_order, 500).is_err());
        assert!(sentence_playback_ranges(grouped, &words, 350).is_err());
        let mut no_mapping = grouped.clone();
        no_mapping.words = None;
        assert!(sentence_playback_ranges(&no_mapping, &words, 500).is_err());

        // Multiple spoken words may map to one source amount; the model's
        // merged WordTiming still represents a single source group.
        let mut expanded = grouped.clone();
        expanded.words.as_mut().unwrap().insert(
            1,
            WordMapping {
                source_bytes: words[0].source_bytes.clone(),
                phoneme_bytes: 5..6,
            },
        );
        assert_eq!(
            sentence_playback_ranges(&expanded, &words, 500)
                .unwrap()
                .len(),
            2
        );
        let mut reversed_sentences = grouped.clone();
        reversed_sentences.sentences.swap(0, 1);
        assert!(sentence_playback_ranges(&reversed_sentences, &words, 500).is_err());
    }
}
