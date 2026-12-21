//! Selection for the opt-in Android diagnostic; lengths are 24 kHz frames.
pub const NORMAL_LIMIT: usize = 24_000 * 20;
const WINDOW_LIMIT: usize = 24_000 * 60;

#[derive(Debug, PartialEq, Eq)]
pub enum Route { Normal, Windowed }

/// Keep the existing algorithm through its entire supported range. Reject
/// longer inputs before model inference rather than implying timing exists.
pub fn route(frames: usize) -> Result<Route, String> {
    if frames <= NORMAL_LIMIT { Ok(Route::Normal) }
    else if frames <= WINDOW_LIMIT { Ok(Route::Windowed) }
    else { Err("Experimental windowed alignment exceeds 60 seconds".into()) }
}

/// A failed experimental alignment stays failed; never replace it with a
/// guessed timing or an implicit full-model fallback.
pub fn execute<T>(frames: usize, run: impl FnOnce(Route) -> Result<T, String>) -> Result<T, String> {
    run(route(frames)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_range_keeps_normal_alignment() {
        assert_eq!(route(0), Ok(Route::Normal));
        assert_eq!(route(NORMAL_LIMIT), Ok(Route::Normal));
    }

    #[test]
    fn only_bounded_long_audio_uses_windowed_alignment() {
        assert_eq!(route(NORMAL_LIMIT + 1), Ok(Route::Windowed));
        assert_eq!(route(WINDOW_LIMIT), Ok(Route::Windowed));
        assert!(route(WINDOW_LIMIT + 1).is_err());
        assert!(route(usize::MAX).is_err());
    }

    #[test]
    fn errors_propagate_and_oversized_audio_never_invokes_inference() {
        assert_eq!(execute(NORMAL_LIMIT + 1, |route| {
            assert_eq!(route, Route::Windowed);
            Err::<(), _>("cancelled".to_owned())
        }), Err("cancelled".to_owned()));
        let mut invoked = false;
        assert!(execute(WINDOW_LIMIT + 1, |_| {
            invoked = true;
            Ok(())
        }).is_err());
        assert!(!invoked);
    }
}
