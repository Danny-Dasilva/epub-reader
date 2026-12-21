//! Detect a cache trim without treating the initial inventory as a trim.
#[derive(Default)]
pub struct Generation(Option<u64>);

impl Generation {
    pub fn is_current(&self, current: u64) -> bool { self.0 == Some(current) }

    pub fn changed(&mut self, current: u64) -> bool {
        self.0.replace(current).is_some_and(|previous| previous != current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_trim_once_and_accepts_new_baseline() {
        let mut generation = Generation::default();
        assert!(!generation.is_current(0));
        assert!(!generation.changed(0));
        assert!(generation.is_current(0));
        assert!(!generation.changed(0));
        assert!(generation.changed(1));
        assert!(!generation.changed(1));
        assert!(generation.changed(4));
    }
}
