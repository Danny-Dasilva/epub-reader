//! Conservative assembly of independently synthesized PCM segments.
//! No crossfade, signal threshold or inferred speech detection is used.
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Segment<'a> {
    pub pcm: &'a [f32],
    /// Source intervals on this segment's sample timeline; never trim these.
    pub protected: &'a [Range<usize>],
}

#[derive(Clone, Copy, Debug)]
pub struct SeamPolicy {
    /// Maximum samples removed from both sides combined at a single seam.
    pub max_trim_frames: usize,
    /// Minimum existing digital silence to preserve at each seam. No silence is added.
    pub min_gap_frames: usize,
    /// Ignore short exact-zero runs; they may simply be waveform zero crossings.
    pub min_silence_frames: usize,
}

impl SeamPolicy {
    /// Default keeps all samples; enable trimming explicitly after listening tests.
    pub const fn disabled() -> Self {
        Self {
            max_trim_frames: 0,
            min_gap_frames: 0,
            min_silence_frames: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adjustment {
    pub left_trim: usize,
    pub right_trim: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShiftedRange {
    pub segment: usize,
    pub samples: Range<usize>,
}
#[derive(Clone, Debug)]
pub struct Assembly {
    pub pcm: Vec<f32>,
    pub protected: Vec<ShiftedRange>,
    pub seams: Vec<Adjustment>,
}

/// Concatenate PCM, optionally removing only mathematically exact zero samples
/// at segment boundaries. This does not establish whether an unvoiced word or
/// intentional pause was damaged; such listening validation remains necessary.
/// Protected token/word intervals are never removed and move with the audio.
pub fn assemble(segments: &[Segment<'_>], policy: SeamPolicy) -> Result<Assembly, &'static str> {
    if segments.iter().any(|s| {
        s.pcm.is_empty()
            || s.pcm.iter().any(|v| !v.is_finite())
            || s.protected
                .iter()
                .any(|r| r.start >= r.end || r.end > s.pcm.len())
    }) {
        return Err("empty or invalid PCM, or protected range outside segment");
    }
    let mut pcm = Vec::new();
    let mut protected = Vec::new();
    let mut seams = Vec::new();
    let mut last_start = 0;
    let mut last_head_trim = 0;
    for (index, segment) in segments.iter().enumerate() {
        let mut right_trim = 0;
        if index > 0 {
            let previous = &segments[index - 1];
            let prior_floor = previous
                .protected
                .iter()
                .map(|r| r.end)
                .max()
                .unwrap_or(last_head_trim)
                .saturating_sub(last_head_trim)
                + last_start;
            let trailing = pcm
                .iter()
                .rev()
                .take_while(|&&x| x == 0.0)
                .count()
                .min(pcm.len() - prior_floor);
            let first_protected = segment
                .protected
                .iter()
                .map(|r| r.start)
                .min()
                .unwrap_or(segment.pcm.len());
            let leading = segment
                .pcm
                .iter()
                .take_while(|&&x| x == 0.0)
                .count()
                .min(first_protected);
            let trailing = if trailing >= policy.min_silence_frames {
                trailing
            } else {
                0
            };
            let leading = if leading >= policy.min_silence_frames {
                leading
            } else {
                0
            };
            let removable = (trailing + leading)
                .saturating_sub(policy.min_gap_frames)
                .min(policy.max_trim_frames);
            let left_trim = removable.min(trailing);
            right_trim = (removable - left_trim).min(leading);
            pcm.truncate(pcm.len() - left_trim);
            seams.push(Adjustment {
                left_trim,
                right_trim,
            });
        }
        last_start = pcm.len();
        last_head_trim = right_trim;
        pcm.extend_from_slice(&segment.pcm[right_trim..]);
        for r in segment.protected {
            protected.push(ShiftedRange {
                segment: index,
                samples: last_start + r.start - right_trim..last_start + r.end - right_trim,
            });
        }
    }
    Ok(Assembly {
        pcm,
        protected,
        seams,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_concatenates_without_changing_samples_or_marks() {
        let left = [0.5, 0., 0.];
        let right = [0., 0.4];
        let marks = [0..1];
        let marks2 = [1..2];
        let a = assemble(
            &[
                Segment {
                    pcm: &left,
                    protected: &marks,
                },
                Segment {
                    pcm: &right,
                    protected: &marks2,
                },
            ],
            SeamPolicy::disabled(),
        )
        .unwrap();
        assert_eq!(a.pcm, [0.5, 0., 0., 0., 0.4]);
        assert_eq!(a.protected[1].samples, 4..5);
    }
    #[test]
    fn exact_zero_trimming_preserves_gap_cap_and_token_offsets() {
        let left = [0.5, 0., 0., 0.];
        let right = [0., 0., 0.4];
        let a = assemble(
            &[
                Segment {
                    pcm: &left,
                    protected: &[0..1],
                },
                Segment {
                    pcm: &right,
                    protected: &[2..3],
                },
            ],
            SeamPolicy {
                max_trim_frames: 3,
                min_gap_frames: 2,
                min_silence_frames: 1,
            },
        )
        .unwrap();
        assert_eq!(a.pcm, [0.5, 0., 0., 0.4]);
        assert_eq!(
            a.seams,
            [Adjustment {
                left_trim: 3,
                right_trim: 0
            }]
        );
        assert_eq!(a.protected[1].samples, 3..4);
    }
    #[test]
    fn never_trims_nonzero_or_protected_samples() {
        let left = [0.4, 0., 0.];
        let right = [0., 0.000001, 0.3];
        let a = assemble(
            &[
                Segment {
                    pcm: &left,
                    protected: &[1..3],
                },
                Segment {
                    pcm: &right,
                    protected: &[0..1],
                },
            ],
            SeamPolicy {
                max_trim_frames: 100,
                min_gap_frames: 0,
                min_silence_frames: 1,
            },
        )
        .unwrap();
        assert_eq!(a.pcm, [0.4, 0., 0., 0., 0.000001, 0.3]);
    }
    #[test]
    fn tracks_offsets_after_trimming_multiple_heads() {
        let first = [1.];
        let second = [0., 0., 0., 1., 0.];
        let third = [0., 0., 1.];
        let assembled = assemble(
            &[
                Segment {
                    pcm: &first,
                    protected: &[0..1],
                },
                Segment {
                    pcm: &second,
                    protected: &[3..4],
                },
                Segment {
                    pcm: &third,
                    protected: &[2..3],
                },
            ],
            SeamPolicy {
                max_trim_frames: 2,
                min_gap_frames: 0,
                min_silence_frames: 1,
            },
        )
        .unwrap();
        assert_eq!(assembled.pcm, [1., 0., 1., 0., 1.]);
        assert_eq!(assembled.protected[1].samples, 2..3);
        assert_eq!(assembled.protected[2].samples, 4..5);
    }
}
