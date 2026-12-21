//! Bound removal of very low amplitude PCM after a mapped sentence.

const QUIET_PEAK: f32 = 1e-6;
pub const MAX_TRIM_MS: u64 = 60;

/// Return the playback length for an eligible within-paragraph join. Keep
/// every mapped frame and at least 120 ms of quiet PCM. The caller supplies
/// the original final-word endpoint before any display-only correction.
pub fn compact_quiet_tail(pcm: &[f32], protected_end: u64, rate: u32) -> usize {
    let original = pcm.len();
    let Ok(protected_end) = usize::try_from(protected_end) else { return original; };
    if rate < 8_000 || protected_end == 0 || protected_end >= original { return original; }

    let frames = |millis: u64| (u64::from(rate) * millis / 1_000) as usize;
    let keep = frames(120);
    let minimum_trim = frames(20);
    let scan_frames = (original - protected_end).min(keep + frames(MAX_TRIM_MS));
    if scan_frames < keep + minimum_trim { return original; }

    let quiet = pcm[original - scan_frames..].iter().rev()
        .take_while(|sample| sample.abs() <= QUIET_PEAK).count();
    let trim = quiet.saturating_sub(keep);
    if trim >= minimum_trim { original - trim } else { original }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_the_cut_and_preserves_the_quiet_guard_and_original_prefix() {
        let mut pcm = vec![2.5e-7; 24_000];
        pcm[..18_000].fill(0.5);
        assert_eq!(compact_quiet_tail(&pcm, 18_000, 24_000), 22_560);
        let end = compact_quiet_tail(&pcm, 20_400, 24_000);
        assert_eq!(end, 23_280);
        assert!(pcm[20_400..end].iter().all(|&sample| sample == 2.5e-7));
        assert_eq!(end - 20_400, 2_880);
        assert_eq!(pcm.len(), 24_000);
    }

    #[test]
    fn rejects_short_tails_signals_and_invalid_positions() {
        let mut pcm = vec![0.; 24_000];
        assert_eq!(compact_quiet_tail(&pcm, 20_641, 24_000), 24_000);
        assert_eq!(compact_quiet_tail(&pcm, 24_001, 24_000), 24_000);
        assert_eq!(compact_quiet_tail(&pcm, 0, 24_000), 24_000);
        assert_eq!(compact_quiet_tail(&pcm, 3_600, 0), 24_000);
        pcm[20_700] = -1.1e-6;
        assert_eq!(compact_quiet_tail(&pcm, 18_000, 24_000), 24_000);
        pcm[20_700] = f32::NAN;
        assert_eq!(compact_quiet_tail(&pcm, 18_000, 24_000), 24_000);
    }
}
