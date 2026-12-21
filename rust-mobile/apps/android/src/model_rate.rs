//! Validate the loaded voice's output rate before starting playback.

/// Both the Android playback clock and the CTC preprocessor currently expect
/// 24 kHz PCM. Reject a mismatched model before any audio is played rather
/// than silently changing its speed or assigning incorrect word times.
pub fn validate(rate: u32) -> Result<u32, String> {
    if rate == 24_000 {
        Ok(rate)
    } else {
        Err(format!(
            "This voice outputs {rate} Hz; Android playback currently requires 24000 Hz. Reinstall a compatible voice model."
        ))
    }
}

/// Cached PCM is usable only at its validated original sample rate.
pub fn cache_compatible(stored: u32, output: u32) -> bool {
    stored == output && validate(stored).is_ok()
}

#[cfg(test)]
mod tests {
    use super::validate;

    #[test]
    fn accepts_only_the_rate_used_by_output_and_alignment() {
        assert_eq!(validate(24_000).unwrap(), 24_000);
        for rate in [0, 16_000, 22_050, 44_100, 48_000] {
            let error = validate(rate).unwrap_err();
            assert!(error.contains(&rate.to_string()));
            assert!(error.contains("24000 Hz"));
        }
    }

    #[test]
    fn cached_pcm_must_match_a_supported_output_rate() {
        assert!(super::cache_compatible(24_000, 24_000));
        assert!(!super::cache_compatible(24_000, 22_050));
        assert!(!super::cache_compatible(22_050, 22_050));
        assert!(!super::cache_compatible(0, 0));
    }
}
