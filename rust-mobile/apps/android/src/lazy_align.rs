//! Benchmark-only decision policy for a deferred alignment model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum State { Deferred, Ready, Failed }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Decision { Cancel, DeferredUnsupported, Load, Align, Unavailable }

pub(super) fn decide(state: State, transcript_supported: bool, live: bool) -> Decision {
    if !live { return Decision::Cancel; }
    match (state, transcript_supported) {
        (State::Deferred, false) => Decision::DeferredUnsupported,
        (State::Deferred, true) => Decision::Load,
        (State::Ready, _) => Decision::Align,
        (State::Failed, _) => Decision::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_openings_defer_then_first_supported_loads() {
        let state = State::Deferred;
        assert_eq!(decide(state, false, true), Decision::DeferredUnsupported);
        assert_eq!(decide(state, false, true), Decision::DeferredUnsupported);
        assert_eq!(decide(state, true, true), Decision::Load);
        assert_eq!(decide(State::Ready, true, true), Decision::Align);
        assert_eq!(decide(State::Ready, false, true), Decision::Align);
    }
    #[test]
    fn failed_model_is_not_reported_as_deferred_or_reloaded() {
        assert_eq!(decide(State::Failed, true, true), Decision::Unavailable);
        assert_eq!(decide(State::Failed, false, true), Decision::Unavailable);
    }
    #[test]
    fn canceled_session_never_requests_load_or_alignment() {
        for state in [State::Deferred, State::Ready, State::Failed] {
            for supported in [false, true] {
                assert_eq!(decide(state, supported, false), Decision::Cancel);
            }
        }
    }
}
