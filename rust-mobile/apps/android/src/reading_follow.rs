//! Reveal a measured text line only when it leaves the reading viewport.
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub enum FollowAction { Resume, SetPreference(bool) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowPosition { Top, Center }

/// Manual scrolling skips the next sentence change, then allows following
/// again on the subsequent change, matching the original reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ManualSuspension {
    skipped: Option<bool>,
    resume_deadline: Option<Instant>,
}

impl ManualSuspension {
    pub fn suspend(&mut self, enabled_and_playing: bool) {
        self.skipped = enabled_and_playing.then_some(false);
        self.resume_deadline = None;
    }
    pub fn clear(&mut self) { self.skipped = None; self.resume_deadline = None; }
    pub fn is_active(&self) -> bool { self.skipped.is_some() }
    /// Resuming playback clears the grace period after two seconds, but does
    /// not itself scroll: follow takes effect on the next sentence advance.
    pub fn pause_changed(&mut self, paused: bool, now: Instant) {
        self.resume_deadline = if !paused && self.skipped == Some(false) {
            now.checked_add(Duration::from_secs(2))
        } else { None };
    }
    pub fn refresh(&mut self, now: Instant) {
        if self.resume_deadline.is_some_and(|deadline| now >= deadline) {
            if self.skipped == Some(false) { self.skipped = Some(true); }
            self.resume_deadline = None;
        }
    }
    pub fn advance(&mut self) -> bool {
        match self.skipped {
            Some(false) => { self.skipped = Some(true); self.resume_deadline = None; false }
            Some(true) => { self.clear(); true }
            None => false,
        }
    }
}

impl FollowPosition {
    pub fn next(self) -> Self {
        match self { Self::Top => Self::Center, Self::Center => Self::Top }
    }
    pub fn label(self) -> &'static str {
        match self { Self::Top => "Top", Self::Center => "Center" }
    }
}

/// Position a measured sentence once, when playback advances. Scroll
/// clamping at the ends of a book is left to the list implementation.
pub fn position_delta(top: f32, height: f32, viewport_top: f32, viewport_bottom: f32,
    position: FollowPosition) -> Option<f32> {
    if ![top, height, viewport_top, viewport_bottom].iter().all(|v| v.is_finite())
        || height <= 0. || viewport_bottom <= viewport_top { return None; }
    let target = match position {
        FollowPosition::Top => viewport_top,
        FollowPosition::Center => viewport_top + (viewport_bottom - viewport_top - height).max(0.) / 2.,
    };
    let delta = top - target;
    (delta.is_finite() && delta.abs() >= 1.).then_some(delta)
}

/// A manual scroll temporarily suspends follow. The first tap resumes it
/// without rewriting the saved setting; an explicit toggle changes it.
pub fn action(enabled: bool, following: bool) -> FollowAction {
    if enabled && !following { FollowAction::Resume }
    else { FollowAction::SetPreference(!enabled) }
}

/// Return the minimum scroll distance that makes the full line visible.
/// A zero-size viewport or non-finite geometry is not evidence to scroll.
pub fn reveal_delta(top: f32, height: f32, viewport_top: f32, viewport_bottom: f32) -> Option<f32> {
    if ![top, height, viewport_top, viewport_bottom].iter().all(|v| v.is_finite())
        || height <= 0. || viewport_bottom <= viewport_top
    {
        return None;
    }
    let bottom = top + height;
    if !bottom.is_finite() { return None; }
    let viewport_height = viewport_bottom - viewport_top;
    // If a line is taller than the viewport, its start is the only stable
    // target; trying to expose both edges would oscillate forever.
    if height >= viewport_height {
        let delta = top - viewport_top;
        return (delta.abs() >= 1.).then_some(delta);
    }
    if top < viewport_top { return Some(top - viewport_top); }
    if bottom > viewport_bottom { return Some(bottom - viewport_bottom); }
    None
}

/// Keep the next wrapped line visible before narration reaches it. Leave
/// short panes the full available height so the current line can still fit.
pub fn follow_line_delta(top: f32, height: f32, viewport_top: f32, viewport_bottom: f32) -> Option<f32> {
    let bottom = if viewport_bottom - viewport_top >= 3. * height {
        viewport_bottom - height
    } else {
        viewport_bottom
    };
    reveal_delta(top, height, viewport_top, bottom)
}

#[cfg(test)]
mod tests {
    use super::{action, follow_line_delta, position_delta, reveal_delta, FollowAction, FollowPosition, ManualSuspension};

    #[test]
    fn following_keeps_the_next_wrapped_line_clear_of_the_player() {
        assert_eq!(reveal_delta(349., 54., 79., 434.), None);
        assert_eq!(follow_line_delta(349., 54., 79., 434.), Some(23.));
        assert_eq!(follow_line_delta(326., 54., 79., 434.), None);
        assert_eq!(follow_line_delta(100., 54., 79., 160.), None);
        assert_eq!(follow_line_delta(122., 54., 79., 160.), Some(16.));
    }

    #[test]
    fn manual_scroll_skips_one_advance_then_resumes_and_can_be_cancelled() {
        let mut suspension = ManualSuspension::default();
        assert!(!suspension.advance());
        suspension.suspend(true);
        assert!(!suspension.advance());
        assert!(suspension.advance());
        assert!(!suspension.advance());
        suspension.suspend(true);
        assert!(!suspension.advance());
        suspension.suspend(true); // a new manual scroll restarts the grace period
        assert!(!suspension.advance());
        suspension.clear();
        assert!(!suspension.advance());
        suspension.suspend(false);
        assert!(!suspension.advance());
        assert!(!suspension.advance());
    }

    #[test]
    fn pause_resume_releases_grace_after_two_seconds_without_scrolling() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let mut suspension = ManualSuspension::default();
        suspension.suspend(true);
        suspension.pause_changed(true, now);
        suspension.pause_changed(false, now);
        suspension.refresh(now + Duration::from_millis(1999));
        assert!(!suspension.advance());
        suspension.suspend(true);
        suspension.pause_changed(false, now);
        suspension.refresh(now + Duration::from_secs(2));
        assert!(suspension.advance());
        suspension.suspend(true);
        suspension.pause_changed(false, now);
        suspension.suspend(true); // a new scroll cancels the old timer
        suspension.refresh(now + Duration::from_secs(3));
        assert!(!suspension.advance());
        suspension.suspend(true);
        suspension.pause_changed(false, now);
        suspension.pause_changed(true, now + Duration::from_secs(1));
        suspension.refresh(now + Duration::from_secs(3));
        assert!(!suspension.advance());
    }

    #[test]
    fn positions_sentence_at_top_or_center_and_rejects_bad_geometry() {
        assert_eq!(position_delta(140., 20., 50., 150., FollowPosition::Top), Some(90.));
        assert_eq!(position_delta(140., 20., 50., 150., FollowPosition::Center), Some(50.));
        assert_eq!(position_delta(90., 20., 50., 150., FollowPosition::Center), None);
        assert_eq!(position_delta(140., 60., 50., 150., FollowPosition::Center), Some(70.));
        assert_eq!(position_delta(60., 150., 50., 150., FollowPosition::Center), Some(10.));
        assert_eq!(position_delta(f32::NAN, 20., 0., 100., FollowPosition::Top), None);
        assert_eq!(position_delta(10., 20., 0., 0., FollowPosition::Center), None);
    }

    #[test]
    fn distinguishes_manual_scroll_from_explicit_preference_changes() {
        assert_eq!(action(true, false), FollowAction::Resume);
        assert_eq!(action(true, true), FollowAction::SetPreference(false));
        assert_eq!(action(false, false), FollowAction::SetPreference(true));
    }

    #[test]
    fn scrolls_only_the_distance_required_to_reveal_a_line() {
        assert_eq!(reveal_delta(100., 20., 50., 150.), None);
        assert_eq!(reveal_delta(140., 20., 50., 150.), Some(10.));
        assert_eq!(reveal_delta(40., 20., 50., 150.), Some(-10.));
        assert_eq!(reveal_delta(50., 100., 50., 150.), None);
        assert_eq!(reveal_delta(60., 150., 50., 150.), Some(10.));
    }

    #[test]
    fn ignores_absent_or_invalid_layout() {
        assert_eq!(reveal_delta(10., 0., 0., 100.), None);
        assert_eq!(reveal_delta(10., 20., 0., 0.), None);
        assert_eq!(reveal_delta(f32::NAN, 20., 0., 100.), None);
        assert_eq!(reveal_delta(f32::MAX, f32::MAX, 0., 100.), None);
    }
}
