//! Coalesce rapid slider updates while an AudioTrack volume change is in flight.
#[derive(Default)]
pub struct VolumeRequests { active: Option<u32>, pending: Option<u32> }

impl VolumeRequests {
    pub fn busy(&self) -> bool { self.active.is_some() }
    pub fn desired(&self) -> Option<u32> { self.pending.or(self.active) }
    pub fn request(&mut self, target: u32, current: u32) -> Option<u32> {
        if target > 100 { return None; }
        if self.busy() { self.pending = Some(target); return None; }
        if target == current { return None; }
        self.active = Some(target);
        Some(target)
    }
    pub fn finish(&mut self, current: u32) -> Option<u32> {
        self.active = None;
        self.pending.take().and_then(|target| self.request(target, current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rapid_changes_keep_only_latest_and_can_return_to_original() {
        let mut q = VolumeRequests::default();
        assert_eq!(q.request(50, 100), Some(50));
        assert_eq!(q.request(25, 100), None);
        assert_eq!(q.request(100, 100), None);
        assert_eq!(q.desired(), Some(100));
        assert_eq!(q.finish(50), Some(100));
        assert!(q.busy());
        assert_eq!(q.finish(100), None);
        assert!(!q.busy());
        assert_eq!(q.desired(), None);
    }
    #[test]
    fn failed_update_and_invalid_input_do_not_lose_latest_valid_target() {
        let mut q = VolumeRequests::default();
        assert_eq!(q.request(50, 100), Some(50));
        q.request(30, 100);
        q.request(101, 100);
        assert_eq!(q.finish(100), Some(30));
        assert_eq!(q.finish(30), None);
        assert_eq!(q.request(30, 30), None);
    }
}
