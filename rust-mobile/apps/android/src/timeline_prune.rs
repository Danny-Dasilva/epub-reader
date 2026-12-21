//! Prefix retention policy for a single, non-seeking playback session.
//! A zero or backward clock never advances pruning. Old entries cannot be
//! reconstructed after a large backward jump; callers must start a new timeline
//! for seeks and avoid presenting stale progress when the old range is absent.

#[derive(Default)]
pub struct Pruner {
    high_water: u64,
}

impl Pruner {
    /// Return prefix lengths to discard. `word_ends` and `segment_ends` are in
    /// timeline insertion order; using only a consumed prefix remains safe if
    /// a long item overlaps later ones. Always retain the last old segment for
    /// progress/sleep state. Margin is in output frames, not wall-clock time.
    pub fn prefixes(
        &mut self,
        frame: u64,
        paused: bool,
        margin: u64,
        word_ends: impl Iterator<Item = u64>,
        segment_ends: impl Iterator<Item = u64>,
    ) -> (usize, usize) {
        if frame == 0 || paused || frame < self.high_water {
            return (0, 0);
        }
        self.high_water = frame;
        let Some(cutoff) = frame.checked_sub(margin) else {
            return (0, 0);
        };
        let words = word_ends.take_while(|&end| end <= cutoff).count();
        let old_segments = segment_ends.take_while(|&end| end <= cutoff).count();
        (words, old_segments.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn prune(
        p: &mut Pruner,
        f: u64,
        paused: bool,
        words: &[u64],
        segments: &[u64],
    ) -> (usize, usize) {
        p.prefixes(
            f,
            paused,
            20,
            words.iter().copied(),
            segments.iter().copied(),
        )
    }
    #[test]
    fn keeps_margin_current_and_last_consumed_segment() {
        let mut p = Pruner::default();
        assert_eq!(
            prune(
                &mut p,
                100,
                false,
                &[20, 79, 80, 90, 110],
                &[30, 50, 80, 100, 150]
            ),
            (3, 2)
        );
    }
    #[test]
    fn ignores_zero_pause_and_regressions_until_clock_catches_up() {
        let mut p = Pruner::default();
        assert_eq!(prune(&mut p, 100, false, &[], &[]), (0, 0));
        assert_eq!(prune(&mut p, 0, false, &[1], &[1, 2]), (0, 0));
        assert_eq!(prune(&mut p, 120, true, &[1], &[1, 2]), (0, 0));
        assert_eq!(prune(&mut p, 99, false, &[1], &[1, 2]), (0, 0));
        assert_eq!(prune(&mut p, 101, false, &[1], &[1, 2]), (1, 1));
    }
    #[test]
    fn empty_and_overlapping_items_do_not_prune_a_later_prefix() {
        let mut p = Pruner::default();
        assert_eq!(prune(&mut p, 100, false, &[90, 30], &[50, 90, 40]), (0, 0));
        assert_eq!(prune(&mut p, 110, false, &[], &[]), (0, 0));
        assert_eq!(prune(&mut p, 110, false, &[], &[0, 0, 0]), (0, 2));
    }
    #[test]
    fn new_session_starts_at_zero_with_independent_watermark() {
        let mut old = Pruner::default();
        assert_eq!(prune(&mut old, 100, false, &[1], &[1, 2]), (1, 1));
        let mut new = Pruner::default();
        assert_eq!(prune(&mut new, 40, false, &[1], &[1, 2]), (1, 1));
    }
}
