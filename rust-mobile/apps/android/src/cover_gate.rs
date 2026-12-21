//! Keep disposable thumbnail work from overlapping after rapid navigation.
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

pub struct Permit(Arc<AtomicBool>);
impl Permit {
    pub fn try_acquire(gate: Arc<AtomicBool>) -> Option<Self> {
        gate.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok()?;
        Some(Self(gate))
    }
}
impl Drop for Permit {
    fn drop(&mut self) { self.0.store(false, Ordering::Release); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn releases_on_drop_and_never_allows_two_workers() {
        let gate = Arc::new(AtomicBool::new(false));
        let permit = Permit::try_acquire(gate.clone()).unwrap();
        assert!(Permit::try_acquire(gate.clone()).is_none());
        drop(permit);
        assert!(Permit::try_acquire(gate).is_some());
    }
}
