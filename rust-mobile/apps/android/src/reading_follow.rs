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

/// How far to scroll so the line being read rests at the chosen position.
/// Pass the sentence's height only while its spoken word is unknown: a sentence
/// that would run off the bottom then rises just enough to fit.
pub fn line_delta(top: f32, height: f32, sentence_height: Option<f32>, viewport_top: f32, viewport_bottom: f32,
    position: FollowPosition) -> Option<f32> {
    if ![top, height, viewport_top, viewport_bottom].iter().all(|v| v.is_finite())
        || height <= 0. || viewport_bottom <= viewport_top { return None; }
    let view = viewport_bottom - viewport_top;
    let mut target = viewport_top + match position {
        // The line drifts upwards by about its own height while it is read.
        FollowPosition::Top => if view >= 4. * height { height * 2. } else { 0. },
        FollowPosition::Center => (view - height).max(0.) / 2.,
    };
    if let Some(sentence) = sentence_height.filter(|height| height.is_finite()) {
        target = target.min(viewport_bottom - sentence).max(viewport_top);
    }
    let delta = top - target;
    delta.is_finite().then_some(delta)
}

/// How far reading has come towards the next line, in pixels down the page:
/// nothing at the start of a line, the whole way at its end. Following this
/// instead of the line itself scrolls at the pace of the voice, where the line
/// alone would move the page once and then hold it still.
/// A short last line would still hurry the page on to the next paragraph, so
/// the paragraph as a whole sets the pace, about a line ahead or behind.
/// `read` is the part of the paragraph's text before this place. `first` and
/// `last` are where that text starts and ends; `row` is its left, top, right
/// and bottom edge with the space around it.
pub fn drift(at: (f32, f32), read: f32, height: f32, first: (f32, f32), last: (f32, f32), row: [f32; 4]) -> f32 {
    let [left, top, right, bottom] = row;
    let ends_here = at.1 + height / 2. > last.1;
    let line_end = if ends_here { last.0 } else { right - (first.0 - left).max(0.) };
    let last_advance = (bottom + first.1 - top - last.1).clamp(height, height * 4.);
    let advance = if ends_here { last_advance } else { height };
    let by_line = ((at.0 - first.0) / (line_end - first.0).max(1.)).clamp(0., 1.) * advance;
    let by_text = first.1 + read.clamp(0., 1.) * (last.1 - first.1 + last_advance) - at.1;
    if !by_line.is_finite() || !by_text.is_finite() || !height.is_finite() { return 0. }
    by_text.clamp(by_line - height * 1.25, by_line + height * 1.25)
}

/// Scrolls towards a moving target without steps: a critically damped spring,
/// so a new line picks up the current speed and never overshoots.
#[derive(Debug, Default)]
pub struct Glide {
    velocity: f32,
    last: Option<Instant>,
    /// Distance when it last changed, and what has been scrolled since.
    measured: f32,
    unanswered: f32,
    /// Distance left when the list could not scroll any further.
    blocked: Option<f32>,
}

impl Glide {
    /// Higher is quicker. Reading is followed gently, so that single words and
    /// pauses do not show; a place several lines away is reached quickly.
    const READING: f32 = 2.5;
    const CATCHING_UP: f32 = 6.;

    fn stiffness(distance: f32, line: f32) -> f32 {
        let away = ((distance.abs() / line.max(1.) - 1.2) / 3.).clamp(0., 1.);
        Self::READING + (Self::CATCHING_UP - Self::READING) * away
    }

    pub fn stop(&mut self) { *self = Self::default(); }

    /// The next distance is only a direction, so an unchanged one is no sign
    /// that the list has reached its end.
    pub fn keep_going(&mut self) { self.unanswered = 0.; self.blocked = None; }

    /// The part of `distance` to scroll in this frame, or `None` at rest.
    pub fn step(&mut self, distance: f32, line: f32, now: Instant, animate: bool) -> Option<f32> {
        if !distance.is_finite() { self.stop(); return None; }
        if let Some(blocked) = self.blocked {
            if (distance - blocked).abs() < 1. { return None; }
            self.blocked = None;
        }
        let Some(last) = self.last.filter(|_| animate) else {
            if distance.abs() < 2. { self.stop(); return None; }
            if !animate {
                self.stop();
                self.blocked = Some(distance);
                return Some(distance);
            }
            self.measured = distance;
            self.unanswered = 0.;
            return Some(self.advance(distance, line, 1. / 60., now));
        };
        if distance.abs() < 0.5 && self.velocity.abs() < 2. { self.stop(); return None; }
        if (distance - self.measured).abs() >= 0.5 {
            self.measured = distance;
            self.unanswered = 0.;
        } else if self.unanswered.abs() > 6. {
            self.stop();
            self.blocked = Some(distance);
            return None;
        }
        // A late frame continues the motion instead of leaping to catch up.
        let elapsed = now.saturating_duration_since(last).as_secs_f32().clamp(0.001, 0.04);
        Some(self.advance(distance, line, elapsed, now))
    }

    fn advance(&mut self, distance: f32, line: f32, elapsed: f32, now: Instant) -> f32 {
        let stiffness = Self::stiffness(distance, line);
        // Any faster would run past the place while slowing down for it.
        if self.velocity * distance > 0. {
            self.velocity = self.velocity.abs().min(stiffness * distance.abs()).copysign(distance);
        }
        let decay = (-stiffness * elapsed).exp();
        let drive = self.velocity - stiffness * distance;
        let step = distance + (drive * elapsed - distance) * decay;
        self.velocity = (self.velocity - stiffness * drive * elapsed) * decay;
        self.unanswered += step;
        self.last = Some(now);
        step
    }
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

#[cfg(test)]
mod tests {
    use super::{action, drift, line_delta, reveal_delta, FollowAction, FollowPosition, Glide, ManualSuspension};
    use std::time::{Duration, Instant};

    /// Plays `distance` out at 60 frames a second, with the list able to scroll at most `room`.
    fn glide(distance: f32, room: f32) -> (Vec<f32>, Glide, Instant) {
        let (mut glide, mut now, mut moved, mut steps) = (Glide::default(), Instant::now(), 0_f32, Vec::new());
        while let Some(step) = glide.step(distance - moved, 38., now, true) {
            moved = (moved + step).min(room);
            steps.push(moved);
            now += Duration::from_micros(16_667);
            assert!(steps.len() < 300, "never settles");
        }
        (steps, glide, now)
    }

    #[test]
    fn a_glide_reaches_the_next_line_in_small_steps_without_overshooting() {
        for distance in [38., 240., 900.] {
            let (steps, _, _) = glide(distance, f32::MAX);
            assert!((steps.last().unwrap() - distance).abs() < 0.6);
            assert!(steps.windows(2).all(|pair| pair[1] >= pair[0] && pair[1] - pair[0] < distance * 0.06), "{steps:?}");
            assert!(steps[0] < distance * 0.02);
            assert!((60..200).contains(&steps.len()), "{}", steps.len());
        }
    }

    #[test]
    fn a_new_line_during_a_glide_keeps_the_speed() {
        let (mut glide, mut now, mut left) = (Glide::default(), Instant::now(), 100_f32);
        let mut last = 0.;
        for frame in 0..40 {
            if frame == 12 { left += 40.; }
            let step = glide.step(left, 38., now, true).unwrap();
            assert!((step - last).abs() < 1.5, "frame {frame}: {last} then {step}");
            left -= step;
            last = step;
            now += Duration::from_micros(16_667);
        }
    }

    /// A paragraph of twenty full lines.
    fn paragraph_drift((x, y): (f32, f32), line: f32) -> f32 {
        let read = (y / line % 20. + x / 340.) / 20.;
        let y = y % (20. * line);
        drift((x, y), read, line, (0., 0.), (340., 19. * line), [0., 0., 340., 20. * line])
    }

    /// Words of uneven length, with pauses between sentences, at two speeds.
    #[test]
    fn the_page_keeps_moving_at_the_pace_of_the_voice() {
        const LINE: f32 = 38.;
        for rate in [1_f32, 2.] {
            let (mut glide, mut now) = (Glide::default(), Instant::now());
            let (mut moved, mut clock, mut next, mut x, mut line, mut place) = (0_f32, 0_f32, 0_f32, 0_f32, 0_f32, (0., 0.));
            let (mut speeds, mut word) = (Vec::new(), 0);
            while word < 300 {
                if clock >= next {
                    let letters = [3., 7., 2., 4., 9., 5., 3., 6., 11., 4.][word % 10];
                    let width = (letters + 1.) * 9.2;
                    if x + width > 340. { x = 0.; line += LINE; }
                    place = (line, paragraph_drift((x, line), LINE));
                    x += width;
                    word += 1;
                    next += (0.1 + 0.052 * letters + if word % 14 == 0 { 0.5 } else { 0. }) / rate;
                }
                let step = glide.step(place.0 + place.1 - moved, LINE, now, true).unwrap_or(0.);
                moved += step;
                if clock > 5. {
                    speeds.push(step * 60.);
                    assert!((place.0 - moved).abs() < LINE * 1.3, "the spoken line left the middle");
                }
                clock += 1. / 60.;
                now += Duration::from_micros(16_667);
            }
            let mean = speeds.iter().sum::<f32>() / speeds.len() as f32;
            assert!(speeds.iter().all(|speed| *speed > mean * 0.25 && *speed < mean * 2.), "{rate}");
        }
    }

    #[test]
    fn drift_runs_from_one_line_to_the_next() {
        let row = [0., 100., 380., 230.];
        let at = |x, y, read| drift((x, y), read, 38., (20., 104.), (360., 180.), row);
        // Three full lines and the space below them: 130 pixels for all the text.
        assert_eq!(at(20., 104., 0.), 0.);
        assert!((at(190., 104., 1. / 6.) - 130. / 6.).abs() < 0.01);
        assert!((at(20., 142., 1. / 3.) - (130. / 3. - 38.)).abs() < 0.01);
        assert_eq!(at(360., 180., 1.), 54.);
        assert_eq!(drift((f32::NAN, 0.), 0., 38., (0., 0.), (0., 0.), [0.; 4]), 0.);
    }

    #[test]
    fn a_short_last_line_does_not_hurry_the_page() {
        // Three full lines and a fifth of one, then the space between paragraphs.
        let (line, width) = (38., 340.);
        let place = |text: f32| {
            let row = (text.min(3.19)).floor();
            row * line + drift(((text - row) * width, row * line), text / 3.2, line, (0., 0.), (0.2 * width, 3. * line),
                [0., 0., width, 4. * line + 20.])
        };
        let steps: Vec<f32> = (0..32).map(|step| place((step + 1) as f32 * 0.1) - place(step as f32 * 0.1)).collect();
        let mean = (4. * line + 20.) / 32.;
        assert!(steps.iter().all(|step| *step > 0. && *step < mean * 2.), "{steps:?}");
        // By lines alone the last two steps would take 29 pixels each.
        assert!((place(3.2) - (4. * line + 20.)).abs() < 0.1);
    }

    #[test]
    fn a_glide_rests_at_the_end_of_the_list_and_on_small_offsets() {
        let (steps, mut glide, now) = glide(200., 50.);
        assert_eq!(steps.last(), Some(&50.));
        assert_eq!(glide.step(150., 38., now, true), None);
        assert!(glide.step(190., 38., now, true).is_some());
        assert_eq!(Glide::default().step(1.5, 38., now, true), None);
        assert_eq!(Glide::default().step(f32::NAN, 38., now, true), None);
    }

    #[test]
    fn without_animations_the_line_is_placed_once() {
        let (mut glide, now) = (Glide::default(), Instant::now());
        assert_eq!(glide.step(120., 38., now, false), Some(120.));
        assert_eq!(glide.step(120., 38., now, false), None);
        assert_eq!(glide.step(0.2, 38., now, false), None);
        assert_eq!(glide.step(-60., 38., now, false), Some(-60.));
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
    fn the_spoken_line_rests_at_the_chosen_position() {
        use FollowPosition::{Center, Top};
        assert_eq!(line_delta(140., 20., None, 50., 150., Center), Some(50.));
        assert_eq!(line_delta(90., 20., None, 50., 150., Center), Some(0.));
        assert_eq!(line_delta(140., 20., None, 50., 150., Top), Some(50.));
        assert_eq!(line_delta(140., 40., None, 50., 150., Top), Some(90.));
        // A whole sentence stays visible while its spoken word is unknown.
        assert_eq!(line_delta(90., 20., Some(40.), 50., 150., Center), Some(0.));
        assert_eq!(line_delta(90., 20., Some(80.), 50., 150., Center), Some(20.));
        assert_eq!(line_delta(90., 20., Some(300.), 50., 150., Center), Some(40.));
        assert_eq!(line_delta(f32::NAN, 20., None, 0., 100., Top), None);
        assert_eq!(line_delta(10., 20., None, 0., 0., Center), None);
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
