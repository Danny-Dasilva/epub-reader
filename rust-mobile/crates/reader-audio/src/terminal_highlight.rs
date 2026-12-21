//! Correct the visual end of an eligible model-timed terminal word.
use std::ops::Range;

/// Shorten a model-timed final highlight when the end of the same PCM buffer
/// sustains very low amplitude. Preserve a guard after the last signal peak,
/// and leave the original range when the evidence is weak.
pub fn terminal_highlight_end(pcm: &[f32], word: Range<u64>, rate: u32) -> u64 {
    terminal_highlight_end_with(pcm.len(), word, rate, |range| &pcm[range])
}

/// Give foreign runtimes the bounded range to copy before scanning the PCM.
pub fn terminal_highlight_end_with<T: AsRef<[f32]>>(
    pcm_len: usize, word: Range<u64>, rate: u32, read_tail: impl FnOnce(Range<usize>) -> T,
) -> u64 {
    let original = word.end;
    let Ok(start) = usize::try_from(word.start) else { return original; };
    let Ok(end) = usize::try_from(word.end) else { return original; };
    let frames = |ms: u64| (u64::from(rate) * ms / 1_000) as usize;
    if rate < 8_000 || start >= end || end > pcm_len || pcm_len - end > frames(450) {
        return original;
    }
    let scan_start = start.max(end.saturating_sub(frames(750)));
    let tail = read_tail(scan_start..pcm_len);
    let tail = tail.as_ref();
    if tail.len() != pcm_len - scan_start { return original; }
    let Some(peak) = tail[..end - scan_start].iter().try_fold(0_f32, |peak, sample| {
        sample.is_finite().then(|| peak.max(sample.abs()))
    }) else { return original; };
    if peak < 0.015 { return original; }
    // Use both a local relative threshold (-40 dB) and a low absolute
    // ceiling (about -54 dBFS) so a loud vowel does not mask a softer final sound.
    let threshold = (peak * 0.01).min(0.002);
    let Some(last) = tail.iter().rposition(|sample| !sample.is_finite() || sample.abs() > threshold) else {
        return original;
    };
    let max_trim = frames(180).min((end - start) / 3);
    let guarded_end = (scan_start + last + 1).saturating_add(frames(65));
    let candidate = guarded_end.max(end - max_trim);
    if end.saturating_sub(candidate) >= frames(30) { candidate as u64 } else { original }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreign_runtime_reads_only_the_bounded_tail() {
        let mut pcm = vec![0.; 480_000];
        pcm[460_000..470_000].fill(0.25);
        let word = 430_000..478_000;
        let copied = terminal_highlight_end_with(pcm.len(), word.clone(), 24_000, |range| {
            assert_eq!(range, 460_000..480_000);
            pcm[range].to_vec()
        });
        assert_eq!(copied, 473_680);
        assert_eq!(terminal_highlight_end(&pcm, word, 24_000), copied);
    }

    #[test]
    fn terminal_hold_is_bounded_and_never_removes_the_word() {
        let mut pcm = vec![0.; 24_000];
        pcm[4_800..14_400].fill(0.25);
        let end = terminal_highlight_end(&pcm, 4_800..21_600, 24_000);
        assert_eq!(end, 17_280);
        // A short mark is protected by its own length as well as the time cap.
        assert_eq!(terminal_highlight_end(&pcm, 13_680..15_840, 24_000), 15_840);
        assert!(pcm[14_400..].iter().all(|&sample| sample == 0.));
    }

    #[test]
    fn preserves_late_quiet_peaks_invalid_data_and_unverified_tails() {
        let mut pcm = vec![0.; 24_000];
        pcm[4_800..14_400].fill(0.25);
        pcm[20_900] = 0.0021;
        assert_eq!(terminal_highlight_end(&pcm, 4_800..21_600, 24_000), 21_600);
        pcm[20_900] = 0.;
        pcm[22_000] = f32::NAN;
        assert_eq!(terminal_highlight_end(&pcm, 4_800..21_600, 24_000), 21_600);
        assert_eq!(terminal_highlight_end(&vec![0.; 24_000], 4_800..21_600, 24_000), 21_600);
        assert_eq!(terminal_highlight_end(&pcm, 4_800..9_600, 24_000), 9_600);
        assert_eq!(terminal_highlight_end(&pcm, 4_800..25_000, 24_000), 25_000);
        pcm[4_800..14_400].fill(0.03);
        pcm[20_900] = 0.0004;
        pcm[22_000] = 0.;
        assert_eq!(terminal_highlight_end(&pcm, 4_800..21_600, 24_000), 21_600);
    }
}
