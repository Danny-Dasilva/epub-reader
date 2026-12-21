//! One-time claim for a service intent, while its pending-jobs map is locked.
use std::sync::atomic::{AtomicBool, Ordering};

pub fn claim(claimed: &mut bool, alive: &AtomicBool) -> bool {
    if *claimed || !alive.load(Ordering::Acquire) {
        return false;
    }
    *claimed = true;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_or_duplicate_intents_cannot_claim_job() {
        let alive = AtomicBool::new(true);
        let mut claimed = false;
        assert!(claim(&mut claimed, &alive));
        assert!(!claim(&mut claimed, &alive));
        alive.store(false, Ordering::Release);
        let mut other = false;
        assert!(!claim(&mut other, &alive));
        assert!(!other);
    }
}
