//! State for holding Android playback at a chapter boundary.
//!
//! A caller must serialize every method with timer edits and submission
//! reservations. Never keep that lock over a platform write: the reservation
//! records the outstanding range until its actual accepted length is known.

/// Count consecutive quiet samples after the last mapped word. The consumer
/// can replace part of this tail with the delay needed to drain AudioTrack.
pub fn replaceable_chapter_silence(pcm: &[f32], protected_end: u64, rate: u32, quiet_limit: f32) -> usize {
    let Ok(covered) = usize::try_from(protected_end) else { return 0; };
    if covered == 0 || rate == 0 { return 0; }

    // At the fastest supported rate, a 100 ms output delay covers 200 ms
    // of source audio. Never inspect more than that suffix.
    let budget = (rate / 5) as usize;
    pcm.iter().rev().take(pcm.len().saturating_sub(covered).min(budget))
        .take_while(|sample| sample.abs() <= quiet_limit).count()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket { pub job: u64, pub epoch: u64, pub revision: u64, pub chapter: usize }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boundary { pub chapter: usize, pub next_chapter: Option<usize>, pub frame: u64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reservation { pub id: u64, pub start: u64, pub frames: u64 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Disarmed, AwaitingBoundary, Submitting, InFlight, Draining, PauseReady, PausePending, Paused, Late }

/// A confirmed pause may last indefinitely. If the platform stops confirming
/// it, bound the wait just as we do while awaiting the initial pause.
pub fn pause_observation_stalled(paused: Option<bool>, elapsed: std::time::Duration) -> bool {
    paused != Some(true) && elapsed >= std::time::Duration::from_secs(20)
}

/// Ordered with timer edits under the caller's sleep-state mutex. Only PCM
/// accepted by the output closes the window for arming the previous chapter.
#[derive(Default)]
pub struct BoundaryAdmission {
    job: Option<u64>,
    chapters: std::collections::BTreeMap<usize, Option<usize>>,
    writing: Option<(u64, usize)>,
}
impl BoundaryAdmission {
    pub fn reserve(&mut self, job: u64, chapter: usize, armed_chapter: Option<usize>) -> Option<bool> {
        if self.writing.is_some() { return None; }
        if armed_chapter == Some(chapter) { return Some(false); }
        self.writing = Some((job, chapter));
        Some(true)
    }
    pub fn finish(&mut self, job: u64, chapter: usize, accepted: bool, completed_successor: Option<usize>) {
        if !self.is_writing(job, chapter) { return; }
        self.writing = None;
        if accepted {
            if self.job != Some(job) { self.job = Some(job); self.chapters.clear(); }
            self.chapters.insert(chapter, completed_successor.filter(|&next| next > chapter));
        }
    }
    /// Once the prior chapter has finished and the next has been accepted,
    /// timer edits can move forward even while the reader is between chapters.
    pub fn current_chapter(&self, job: u64, mut chapter: usize) -> usize {
        if self.job == Some(job) {
            while let Some(Some(next)) = self.chapters.get(&chapter) {
                chapter = *next;
            }
        }
        chapter
    }

    pub fn is_writing(&self, job: u64, chapter: usize) -> bool {
        self.writing == Some((job, chapter))
    }
    pub fn is_late(&self, job: u64, chapter: usize) -> bool {
        self.job == Some(job) && self.chapters.contains_key(&chapter)
    }
}

pub struct Gate {
    job: u64,
    epoch: u64,
    revision: u64,
    armed: Option<Ticket>,
    boundary: Option<Boundary>,
    submitted: u64,
    presented: u64,
    next_reservation: u64,
    in_flight: Option<Reservation>,
    pause_pending: bool,
    paused: bool,
}

impl Gate {
    pub fn new(job: u64, epoch: u64) -> Self {
        Self { job, epoch, revision: 0, armed: None, boundary: None, submitted: 0,
            presented: 0, next_reservation: 0, in_flight: None, pause_pending: false, paused: false }
    }

    /// Timer revisions are monotonic within a job/epoch. Equal or older edits
    /// cannot rearm or cancel a newer request.
    pub fn arm(&mut self, ticket: Ticket) -> bool {
        if (ticket.job, ticket.epoch) != (self.job, self.epoch) || ticket.revision <= self.revision { return false; }
        self.revision = ticket.revision;
        self.armed = Some(ticket);
        self.pause_pending = false;
        self.paused = false;
        true
    }

    pub fn disarm(&mut self, job: u64, epoch: u64, revision: u64) -> bool {
        if (job, epoch) != (self.job, self.epoch) || revision <= self.revision { return false; }
        self.revision = revision;
        self.armed = None;
        self.pause_pending = false;
        self.paused = false;
        true
    }

    /// The boundary is discovered before the next chapter's first PCM, or at
    /// end of book when `next_chapter` is None. Regressions are rejected.
    pub fn discover(&mut self, boundary: Boundary) -> bool {
        if boundary.next_chapter == Some(boundary.chapter)
            || self.boundary.is_some_and(|old| boundary.frame < old.frame) { return false; }
        // Once an armed target is known, a later chapter cannot replace it
        // and silently remove the fence (including in the late-arm case).
        if self.armed_boundary().is_some_and(|old| old != boundary) { return false; }
        self.boundary = Some(boundary);
        true
    }

    fn armed_boundary(&self) -> Option<Boundary> {
        let ticket = self.armed?;
        self.boundary.filter(|boundary| boundary.chapter == ticket.chapter)
    }

    pub fn state(&self) -> State {
        if self.armed.is_none() { return State::Disarmed; }
        let Some(boundary) = self.armed_boundary() else { return State::AwaitingBoundary; };
        if self.submitted > boundary.frame || self.presented > boundary.frame { return State::Late; }
        // Any outstanding write may overlap a newly armed/discovered boundary.
        // Do not promise a hold until its accepted length is known.
        if self.in_flight.is_some() { return State::InFlight; }
        if self.paused { return State::Paused; }
        if self.pause_pending { return State::PausePending; }
        if self.submitted < boundary.frame { return State::Submitting; }
        if self.presented < boundary.frame { return State::Draining; }
        State::PauseReady
    }

    /// Reserve no more than the permitted prefix. A zero-sized reservation is
    /// never emitted. Exactly one platform write may be outstanding.
    pub fn reserve(&mut self, requested: u64) -> Option<Reservation> {
        if requested == 0 || self.in_flight.is_some() { return None; }
        if matches!(self.state(), State::Late | State::Draining | State::PauseReady | State::PausePending | State::Paused) { return None; }
        let allowed = self.armed_boundary().map_or(requested, |b| requested.min(b.frame.saturating_sub(self.submitted)));
        let frames = allowed.min(u64::MAX - self.submitted);
        if frames == 0 { return None; }
        self.next_reservation = self.next_reservation.wrapping_add(1);
        let reservation = Reservation { id: self.next_reservation, start: self.submitted, frames };
        self.in_flight = Some(reservation);
        Some(reservation)
    }

    /// A failed or partial platform write commits only its accepted prefix.
    /// An edit racing a write can produce Late, never a false boundary hold.
    pub fn commit(&mut self, reservation: Reservation, accepted: u64) -> bool {
        if self.in_flight != Some(reservation) || accepted > reservation.frames { return false; }
        self.submitted += accepted;
        self.in_flight = None;
        true
    }

    /// Stale or impossible observations do not advance the confirmed head.
    pub fn observe(&mut self, frame: u64) -> bool {
        if frame < self.presented || frame > self.submitted { return false; }
        self.presented = frame;
        true
    }

    pub fn request_pause(&mut self, ticket: Ticket) -> bool {
        if self.armed != Some(ticket) || self.state() != State::PauseReady { return false; }
        self.pause_pending = true;
        true
    }

    pub fn acknowledge_pause(&mut self, ticket: Ticket) -> bool {
        if self.armed != Some(ticket) || self.state() != State::PausePending { return false; }
        self.paused = true;
        true
    }

    /// Resume consumes the one-shot timer only after the matching pause was
    /// acknowledged. The queued post-boundary audio remains the caller's.
    pub fn resume(&mut self, ticket: Ticket) -> bool {
        if self.armed != Some(ticket) || self.state() != State::Paused { return false; }
        self.armed = None;
        self.pause_pending = false;
        self.paused = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_adjustment_is_limited_to_silence_after_the_timed_words() {
        let mut pcm = vec![0.; 24_000];
        let count = |pcm: &[f32], protected_end| replaceable_chapter_silence(pcm, protected_end, 24_000, 1e-6);
        assert_eq!(count(&pcm, 18_000), 4_800);
        assert_eq!(count(&pcm, 23_000), 1_000);
        pcm[23_500] = 0.000_02;
        assert_eq!(count(&pcm, 18_000), 499);
        assert_eq!(replaceable_chapter_silence(&pcm, 18_000, 24_000, 0.0005), 4_800);
        pcm[23_250] = 0.0006;
        assert_eq!(replaceable_chapter_silence(&pcm, 23_500, 24_000, 0.0005), 500);
        assert_eq!(replaceable_chapter_silence(&pcm, 18_000, 24_000, 0.0005), 749);
        pcm[23_999] = f32::NAN;
        assert_eq!(count(&pcm, 18_000), 0);
        assert_eq!(count(&pcm, 0), 0);
        assert_eq!(count(&pcm, 24_001), 0);
    }

    #[test]
    fn timer_moves_to_accepted_successor_only_after_confirmed_cutoff() {
        let mut admission = BoundaryAdmission::default();
        assert_eq!(admission.reserve(7, 1, None), Some(true));
        admission.finish(7, 1, false, Some(3));
        assert_eq!(admission.current_chapter(7, 1), 1);

        assert_eq!(admission.reserve(7, 1, None), Some(true));
        admission.finish(7, 1, true, Some(3));
        assert_eq!(admission.current_chapter(7, 1), 3);
        assert_eq!(admission.current_chapter(8, 1), 1);

        assert_eq!(admission.reserve(7, 3, None), Some(true));
        admission.finish(7, 3, true, None);
        assert_eq!(admission.current_chapter(7, 3), 3);
        assert!(admission.is_late(7, 3));

        assert_eq!(admission.reserve(8, 1, None), Some(true));
        admission.finish(8, 1, true, Some(0));
        assert_eq!(admission.current_chapter(8, 1), 1);
        assert_eq!(admission.current_chapter(7, 1), 1);
    }

    fn ticket(revision: u64) -> Ticket { Ticket { job: 1, epoch: 2, revision, chapter: 3 } }
    fn boundary(frame: u64) -> Boundary { Boundary { chapter: 3, next_chapter: Some(4), frame } }
    fn write(g: &mut Gate, frames: u64) -> Reservation { g.reserve(frames).unwrap() }

    #[test]
    fn lost_pause_observation_has_a_bounded_wait() {
        use std::time::Duration;
        assert!(!pause_observation_stalled(None, Duration::from_millis(19_999)));
        assert!(pause_observation_stalled(None, Duration::from_secs(20)));
        assert!(pause_observation_stalled(Some(false), Duration::from_secs(20)));
        // A known pause is allowed to last longer than the watchdog limit.
        assert!(!pause_observation_stalled(Some(true), Duration::from_secs(120)));
    }

    #[test]
    fn timer_edit_and_boundary_admission_have_a_single_order() {
        let mut admission = BoundaryAdmission::default();
        assert_eq!(admission.reserve(10, 3, Some(3)), Some(false));
        assert!(!admission.is_late(10, 3));
        assert_eq!(admission.reserve(10, 3, None), Some(true));
        assert!(admission.is_writing(10, 3));
        assert_eq!(admission.reserve(10, 4, None), None);
        admission.finish(11, 3, true, None);
        assert!(admission.is_writing(10, 3));
        admission.finish(10, 3, false, None);
        assert!(!admission.is_writing(10, 3));
        assert!(!admission.is_late(10, 3));
        assert_eq!(admission.reserve(10, 3, Some(3)), Some(false));
        assert_eq!(admission.reserve(10, 3, None), Some(true));
        admission.finish(10, 3, true, None);
        assert!(admission.is_late(10, 3));
        assert!(!admission.is_late(11, 3));
        assert!(!admission.is_late(10, 4));
        assert_eq!(admission.reserve(10, 4, Some(3)), Some(true));
        admission.finish(10, 4, true, None);
        assert!(admission.is_late(10, 3));
        assert!(admission.is_late(10, 4));
        assert_eq!(admission.reserve(11, 1, None), Some(true));
        admission.finish(11, 1, true, None);
        assert!(!admission.is_late(10, 4));
    }

    #[test]
    fn early_arm_limits_partial_writes_then_waits_for_presented_boundary() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1)));
        assert!(g.discover(boundary(100)));
        let r = write(&mut g, 200); assert_eq!(r.frames, 100);
        assert!(g.commit(r, 40));
        let r = write(&mut g, 90); assert_eq!((r.start, r.frames), (40, 60));
        assert!(g.commit(r, 60)); assert_eq!(g.state(), State::Draining);
        assert!(g.reserve(1).is_none());
        assert!(g.observe(99)); assert_eq!(g.state(), State::Draining);
        assert!(g.observe(100)); assert_eq!(g.state(), State::PauseReady);
        assert!(g.request_pause(ticket(1))); assert!(g.reserve(1).is_none());
        assert!(g.acknowledge_pause(ticket(1))); assert_eq!(g.state(), State::Paused);
        assert!(g.resume(ticket(1))); assert_eq!(write(&mut g, 5).start, 100);
    }

    #[test]
    fn arming_during_platform_write_is_not_a_false_exact_hold() {
        let mut g = Gate::new(1, 2);
        assert!(g.discover(boundary(100)));
        let r = write(&mut g, 150);
        assert!(g.arm(ticket(1))); assert_eq!(g.state(), State::InFlight);
        assert!(g.commit(r, 101)); assert_eq!(g.state(), State::Late);
        assert!(!g.request_pause(ticket(1)));
        assert!(g.disarm(1, 2, 2)); assert_eq!(write(&mut g, 10).start, 101);
    }

    #[test]
    fn racing_partial_write_can_still_hold_if_no_post_boundary_frames_were_accepted() {
        let mut g = Gate::new(1, 2);
        let r = write(&mut g, 150);
        assert!(g.arm(ticket(1))); assert!(g.discover(boundary(100)));
        assert_eq!(g.state(), State::InFlight);
        assert!(g.commit(r, 70));
        let r = write(&mut g, 100); assert_eq!(r.frames, 30);
        assert!(g.commit(r, 30)); assert_eq!(g.state(), State::Draining);
    }

    #[test]
    fn late_arm_and_stale_timer_edits_are_explicit() {
        let mut g = Gate::new(1, 2); assert!(g.discover(boundary(100)));
        let r = write(&mut g, 101); assert!(g.commit(r, 101));
        assert!(g.arm(ticket(5))); assert_eq!(g.state(), State::Late);
        assert!(!g.disarm(1, 2, 4)); assert!(!g.arm(ticket(5)));
        assert!(!g.arm(Ticket { job: 9, ..ticket(6) }));
        assert!(g.disarm(1, 2, 6)); assert_eq!(g.state(), State::Disarmed);
    }

    #[test]
    fn cancellation_and_rearm_fence_pause_acknowledgements() {
        let mut g = Gate::new(1, 2); assert!(g.arm(ticket(1))); assert!(g.discover(boundary(1)));
        let r = write(&mut g, 1); assert!(g.commit(r, 1)); assert!(g.observe(1));
        assert!(g.request_pause(ticket(1))); assert!(g.disarm(1, 2, 2));
        assert!(!g.acknowledge_pause(ticket(1)));
        assert!(g.arm(ticket(3))); assert!(g.request_pause(ticket(3)));
        assert!(!g.acknowledge_pause(ticket(1))); assert!(g.acknowledge_pause(ticket(3)));
        assert!(!g.resume(ticket(1))); assert!(g.resume(ticket(3)));
    }

    #[test]
    fn newer_arm_keeps_already_discovered_boundary_and_rejects_old_pause() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1)));
        assert!(g.discover(boundary(10)));
        let r = write(&mut g, 10);
        assert!(g.commit(r, 10));
        assert!(g.observe(4));
        assert!(g.arm(ticket(3)));
        assert_eq!(g.state(), State::Draining);
        assert!(g.reserve(1).is_none());
        assert!(g.observe(10));
        assert!(!g.request_pause(ticket(1)));
        assert!(g.request_pause(ticket(3)));
        assert!(g.acknowledge_pause(ticket(3)));
        assert!(g.resume(ticket(3)));
        assert_eq!(write(&mut g, 1).start, 10);
    }

    #[test]
    fn rejects_bad_reservations_and_regressing_or_impossible_heads() {
        let mut g = Gate::new(1, 2); let r = write(&mut g, 10);
        assert!(!g.commit(r, 11)); assert!(g.reserve(1).is_none());
        assert!(g.commit(r, 5)); assert!(!g.commit(r, 1));
        assert!(!g.observe(6)); assert!(g.observe(4)); assert!(!g.observe(3));
        assert!(!g.discover(Boundary { chapter: 3, next_chapter: Some(3), frame: 8 }));
    }

    #[test]
    fn later_boundaries_cannot_erase_the_armed_fence() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1)));
        assert!(g.discover(boundary(10)));
        assert!(!g.discover(Boundary { chapter: 4, next_chapter: Some(5), frame: 20 }));
        assert_eq!(write(&mut g, 30).frames, 10);
    }

    #[test]
    fn varying_write_sizes_and_partial_acceptance_never_cross_an_early_fence() {
        for end in 1..64 {
            for requested in 1..32 {
                let mut g = Gate::new(1, 2);
                assert!(g.arm(ticket(1))); assert!(g.discover(boundary(end)));
                while g.submitted < end {
                    let r = write(&mut g, requested);
                    assert!(r.start + r.frames <= end);
                    let accepted = (r.frames + 1) / 2;
                    assert!(g.commit(r, accepted));
                }
                assert_eq!(g.state(), State::Draining);
                assert!(g.reserve(requested).is_none());
                assert!(g.observe(end)); assert_eq!(g.state(), State::PauseReady);
            }
        }
    }

    #[test]
    fn disarming_during_an_outstanding_write_does_not_drop_accepted_frames() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1))); assert!(g.discover(boundary(10)));
        let r = write(&mut g, 30); assert_eq!(r.frames, 10);
        assert!(g.disarm(1, 2, 2)); assert!(g.commit(r, 7));
        let next = write(&mut g, 30); assert_eq!((next.start, next.frames), (7, 30));
        assert!(!g.request_pause(ticket(1)));
    }

    #[test]
    fn timer_edit_does_not_wait_for_an_outstanding_platform_write() {
        use std::sync::{Arc, Mutex, mpsc};
        let gate = Arc::new(Mutex::new(Gate::new(1, 2)));
        assert!(gate.lock().unwrap().discover(boundary(10)));
        let (reserved_tx, reserved_rx) = mpsc::channel();
        let (continue_tx, continue_rx) = mpsc::channel();
        let writer_gate = gate.clone();
        let writer = std::thread::spawn(move || {
            let reservation = writer_gate.lock().unwrap().reserve(20).unwrap();
            reserved_tx.send(()).unwrap();
            // Simulate a blocked platform write with no gate mutex held.
            continue_rx.recv().unwrap();
            writer_gate.lock().unwrap().commit(reservation, 11)
        });
        reserved_rx.recv().unwrap();
        assert!(gate.lock().unwrap().arm(ticket(1)));
        assert_eq!(gate.lock().unwrap().state(), State::InFlight);
        continue_tx.send(()).unwrap();
        assert!(writer.join().unwrap());
        assert_eq!(gate.lock().unwrap().state(), State::Late);
    }

    #[test]
    fn final_chapter_waits_for_its_actual_end_before_pause() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1)));
        let r = write(&mut g, 25); assert!(g.commit(r, 25));
        assert!(g.discover(Boundary { chapter: 3, next_chapter: None, frame: 25 }));
        assert_eq!(g.state(), State::Draining);
        assert!(g.observe(25)); assert_eq!(g.state(), State::PauseReady);
    }

    #[test]
    fn empty_chapter_holds_before_the_next_chapter() {
        let mut g = Gate::new(1, 2);
        assert!(g.arm(ticket(1))); assert!(g.discover(boundary(0)));
        assert_eq!(g.state(), State::PauseReady);
        assert!(g.reserve(1).is_none());
        assert!(g.request_pause(ticket(1))); assert!(g.acknowledge_pause(ticket(1)));
        assert!(g.resume(ticket(1))); assert_eq!(write(&mut g, 1).start, 0);
    }
}
