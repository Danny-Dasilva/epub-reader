//! Restart a transition without replacing its interactive element identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TapAnimationRestart {
    pub(super) revision: u64,
    pub(super) enabled: bool,
}

pub(super) fn should_restart(previous: Option<TapAnimationRestart>, next: Option<TapAnimationRestart>) -> bool {
    next.is_some_and(|next| next.enabled && Some(next) != previous)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn token(revision: u64, enabled: bool) -> Option<TapAnimationRestart> {
        Some(TapAnimationRestart { revision, enabled })
    }
    #[test]
    fn starts_and_restarts_on_revision_or_reenable_only() {
        assert!(should_restart(None, token(1, true)));
        assert!(!should_restart(token(1, true), token(1, true)));
        assert!(should_restart(token(1, true), token(2, true)));
        assert!(!should_restart(token(1, true), token(2, false)));
        assert!(!should_restart(token(1, false), token(2, false)));
        assert!(should_restart(token(2, false), token(2, true)));
        assert!(!should_restart(token(2, true), None));
    }
}
