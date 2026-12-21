//! Session/job-qualified adapter for elapsed-active-time sleep timers.
//! The caller samples Android's active clock outside the state lock, then
//! presents its epoch and job here; stale and regressed samples are rejected.
use reader_audio::active_sleep::ActiveSleep;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset { Off, Minutes5, Minutes10, Minutes15, Minutes30, Minutes45, Minutes60, Chapter }

fn arm_timer(timer: &mut ActiveSleep, preset: Preset, epoch: u64, now: Duration, running: bool,
    chapter: usize, minutes15: Duration, minutes30: Duration) -> Result<(), &'static str> {
    match preset {
        Preset::Off => { timer.cancel(); Ok(()) },
        Preset::Minutes5 => timer.after(epoch,now,running,chapter,Duration::from_secs(5*60)),
        Preset::Minutes10 => timer.after(epoch,now,running,chapter,Duration::from_secs(10*60)),
        Preset::Minutes15 => timer.after(epoch,now,running,chapter,minutes15),
        Preset::Minutes30 => timer.after(epoch,now,running,chapter,minutes30),
        Preset::Minutes45 => timer.after(epoch,now,running,chapter,Duration::from_secs(45*60)),
        Preset::Minutes60 => timer.after(epoch,now,running,chapter,Duration::from_secs(60*60)),
        Preset::Chapter => timer.at_chapter_end(epoch,now,running,chapter),
    }
}

#[derive(Default)]
pub struct ActiveSleepControl {
    timer: ActiveSleep,
    epoch: u64,
    job: Option<u64>,
    last: Duration,
    chapter: usize,
    started: bool,
    // Retain an expiry until the old output is observed paused or navigation
    // consumes it, so a concurrent handoff cannot silently restart playback.
    pending_expiry: Option<(u64, u64, u64)>,
    last_pause_attempt: Option<Instant>,
    pub preset: Option<Preset>,
    pub revision: u64,
}
impl ActiveSleepControl {
    pub fn begin(&mut self, chapter: usize) -> u64 {
        if !self.timer.is_pending() { self.preset = Some(Preset::Off); }
        if !self.started { self.timer.rebase_pending_chapter(chapter); }
        self.epoch = self.timer.begin(Duration::ZERO, true);
        self.job = None; self.last = Duration::ZERO; self.chapter = chapter; self.started = true; self.pending_expiry = None; self.last_pause_attempt = None;
        self.epoch
    }
    pub fn bind_job(&mut self, epoch: u64, job: u64) -> bool {
        if !self.started || !self.timer.is_current(epoch) || job == 0 || self.job.is_some() { return false; }
        self.job = Some(job); true
    }
    pub fn identity(&self) -> Option<(u64,u64)> { self.job.map(|job| (self.epoch,job)) }
    /// The selected chapter while a chapter-end timer remains armed.
    #[cfg(feature = "experimental-chapter-sleep-gate")]
    pub fn chapter_target(&self, epoch: u64, job: u64) -> Option<(usize, u64)> {
        (self.identity() == Some((epoch, job)) && self.preset == Some(Preset::Chapter))
            .then_some((self.chapter, self.revision))
    }
    pub fn is_pending(&self) -> bool { self.timer.is_pending() }
    /// Last job-qualified observation, or the full duration before playback.
    pub fn remaining(&self) -> Option<Duration> { self.timer.remaining() }
    pub fn sample(&mut self, epoch: u64, job: u64, ms: u64, chapter: Option<usize>) -> Result<Option<u64>, &'static str> {
        if self.identity() != Some((epoch,job)) || !self.timer.is_current(epoch) { return Ok(None); }
        let now = Duration::from_millis(ms);
        let chapter = chapter.unwrap_or(self.chapter);
        let expired = self.timer.observe(epoch, now, true, chapter)?;
        self.last = now; self.chapter = chapter;
        if expired {
            self.preset = Some(Preset::Off);
            self.pending_expiry = Some((epoch, job, self.revision));
            self.last_pause_attempt = None;
            Ok(Some(self.revision))
        } else { Ok(None) }
    }
    pub fn pending_expiry(&self) -> Option<(u64, u64, u64)> { self.pending_expiry }
    /// Claim a bounded-rate retry; the caller must release its lock before JNI.
    pub fn claim_pause_attempt(&mut self, epoch: u64, job: u64, now: Instant) -> Option<u64> {
        let (pending_epoch, pending_job, revision) = self.pending_expiry?;
        if (pending_epoch, pending_job) != (epoch, job) || self.identity() != Some((epoch, job)) {
            return None;
        }
        if self.last_pause_attempt.is_some_and(|last| now.saturating_duration_since(last) < Duration::from_millis(500)) {
            return None;
        }
        self.last_pause_attempt = Some(now);
        Some(revision)
    }
    /// The expiry ticket must be captured before observing the pause, so a
    /// stale pause sample cannot acknowledge a newer timer or replacement job.
    pub fn acknowledge_pause(&mut self, ticket: (u64, u64, u64)) {
        if self.pending_expiry == Some(ticket) {
            self.pending_expiry = None;
            self.last_pause_attempt = None;
        }
    }
    /// Must receive an independently job-qualified, fresh clock sample. A
    /// failed qualification never changes the timer or calls the bridge.
    pub fn set(&mut self, preset: Preset, epoch: u64, job: u64, ms: u64, chapter: usize,
        update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        self.set_with_durations(preset, epoch, job, ms, chapter, Duration::from_secs(15*60), Duration::from_secs(30*60), update_revision)
    }
    pub fn set_with_durations(&mut self, preset: Preset, epoch: u64, job: u64, ms: u64, chapter: usize,
        minutes15: Duration, minutes30: Duration, update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        if self.identity() != Some((epoch,job)) || !self.timer.is_current(epoch) { return Err("Playback is starting; try again shortly.".into()); }
        let now = Duration::from_millis(ms);
        if now < self.last { return Err("Playback clock changed; try again.".into()); }
        self.set_at(preset, now, chapter, minutes15, minutes30, update_revision)
    }
    /// This epoch already belongs to the Play request. Its output clock is
    /// still at zero, and binding the worker will leave its deadline intact.
    pub fn arm_starting(&mut self, preset: Preset, chapter: usize, minutes15: Duration, minutes30: Duration,
        update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        if !self.started || self.job.is_some() || !self.timer.is_current(self.epoch) {
            return Err("Playback is starting; try again shortly.".into());
        }
        self.set_at(preset, Duration::ZERO, chapter, minutes15, minutes30, update_revision)
    }
    fn set_at(&mut self, preset: Preset, now: Duration, chapter: usize, minutes15: Duration, minutes30: Duration,
        update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        self.revision = self.revision.wrapping_add(1);
        self.pending_expiry = None;
        self.last_pause_attempt = None;
        if let Err(error) = update_revision(self.revision) {
            self.timer.cancel(); self.preset = Some(Preset::Off); return Err(error);
        }
        // Java's clock already stops while paused; every delta it returns is
        // active time, so it is deliberately sampled as running here.
        let result = arm_timer(&mut self.timer, preset, self.epoch, now, true, chapter, minutes15, minutes30);
        if let Err(error) = result { self.timer.cancel(); self.preset = Some(Preset::Off); return Err(error.into()); }
        self.last = now; self.chapter = chapter; self.preset = Some(preset); Ok(())
    }
    /// Arm without a playback job. No clock advances until begin() starts the
    /// next session; revision fencing still applies to old pause requests.
    pub fn arm_stopped(&mut self, preset: Preset, chapter: usize, minutes15: Duration, minutes30: Duration,
        update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        if preset == Preset::Off { return self.cancel(update_revision); }
        self.revision = self.revision.wrapping_add(1);
        self.pending_expiry = None; self.last_pause_attempt = None;
        self.timer.stop(); self.job = None; self.started = false; self.last = Duration::ZERO;
        if let Err(error) = update_revision(self.revision) { self.preset = Some(Preset::Off); return Err(error); }
        let epoch = self.timer.begin(Duration::ZERO, false);
        if let Err(error) = arm_timer(&mut self.timer, preset, epoch, Duration::ZERO, false, chapter, minutes15, minutes30) {
            self.timer.stop(); self.preset = Some(Preset::Off); return Err(error.into());
        }
        if let Err(error) = self.timer.handoff(Duration::ZERO, chapter) {
            self.timer.stop(); self.preset = Some(Preset::Off); return Err(error.into());
        }
        self.chapter = chapter; self.preset = Some(preset); Ok(())
    }
    /// Disarm without requiring a live job; cancellation must still work
    /// during startup, navigation or after the output has disappeared.
    pub fn cancel(&mut self, update_revision: impl FnOnce(u64) -> Result<(), String>) -> Result<(), String> {
        self.revision = self.revision.wrapping_add(1);
        self.pending_expiry = None;
        self.last_pause_attempt = None;
        let result = update_revision(self.revision);
        self.timer.cancel(); self.preset = Some(Preset::Off);
        result
    }
    fn handoff(&mut self, chapter: usize, follow_chapter_selection: bool) -> Result<bool, &'static str> {
        if !self.started { return Ok(false); }
        let pending_expiry = self.pending_expiry.is_some_and(|(epoch, job, _)| self.identity() == Some((epoch, job)));
        let expired = if follow_chapter_selection {
            self.timer.handoff_to_selected_chapter(self.last, chapter)?
        } else {
            self.timer.handoff(self.last, chapter)?
        } || pending_expiry;
        self.pending_expiry = None;
        self.last_pause_attempt = None;
        // Preserve the old clock reading across repeated handoffs; the next
        // begin() is what resets the new job's elapsed-time origin to zero.
        self.job = None; self.chapter = chapter;
        if expired { self.preset = Some(Preset::Off); }
        Ok(expired)
    }
    /// Apply an independently job-qualified clock sample immediately before
    /// handoff. A stale job or a sample older than a concurrent poll is ignored.
    pub fn handoff_sampled(&mut self, chapter: usize, sample: Option<(u64, u64, u64)>,
        follow_chapter_selection: bool) -> Result<bool, &'static str> {
        let mut expired = false;
        if let Some((epoch, job, ms)) = sample {
            if self.identity() == Some((epoch, job)) && Duration::from_millis(ms) >= self.last {
                expired = self.sample(epoch, job, ms, None)?.is_some();
            }
        }
        Ok(self.handoff(chapter, follow_chapter_selection)? || expired)
    }
    pub fn finish(&mut self, epoch:u64) -> bool {
        if !self.timer.finish(epoch) { return false; }
        self.job=None; self.started=false; self.preset=Some(Preset::Off); self.pending_expiry=None; self.last_pause_attempt=None; true
    }
    pub fn stop(&mut self) { self.timer.stop(); self.job=None; self.started=false; self.preset=Some(Preset::Off); self.pending_expiry=None; self.last_pause_attempt=None; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_timer_reaches_its_deadline_after_the_same_job_binds() {
        let mut control = ActiveSleepControl::default();
        let short = Duration::from_secs(5);
        let epoch = control.begin(3);
        control.arm_starting(Preset::Minutes15, 3, short, short, |revision| {
            assert_eq!(revision, 1);
            Ok(())
        }).unwrap();
        assert_eq!(control.remaining(), Some(short));
        assert!(control.bind_job(epoch, 17));
        assert_eq!(control.sample(epoch, 17, 4_999, None).unwrap(), None);
        assert_eq!(control.sample(epoch, 17, 5_000, None).unwrap(), Some(1));
    }

    #[cfg(feature = "experimental-chapter-sleep-gate")]
    #[test]
    fn startup_chapter_timer_can_be_cancelled_and_cannot_leak_to_a_replacement() {
        let mut control = ActiveSleepControl::default();
        let short = Duration::from_secs(5);
        assert!(control.arm_starting(Preset::Chapter, 3, short, short, |_| panic!("idle timer edit")).is_err());
        let epoch = control.begin(3);
        control.arm_starting(Preset::Chapter, 3, short, short, |_| Ok(())).unwrap();
        control.cancel(|_| Ok(())).unwrap();
        assert!(control.bind_job(epoch, 17));
        assert_eq!(control.chapter_target(epoch, 17), None);
        assert!(control.arm_starting(Preset::Chapter, 3, short, short, |_| panic!("bound timer edit")).is_err());
        let epoch = control.begin(4);
        control.arm_starting(Preset::Chapter, 4, short, short, |_| Ok(())).unwrap();
        assert!(control.bind_job(epoch, 18));
        assert_eq!(control.chapter_target(epoch, 18), Some((4, 3)));
        let next = control.begin(5);
        assert!(control.bind_job(next, 19));
        assert_eq!(control.chapter_target(next, 19), None);
    }

    #[cfg(feature = "experimental-chapter-sleep-gate")]
    #[test]
    fn chapter_target_is_job_epoch_and_revision_qualified() {
        let mut control = ActiveSleepControl::default();
        control.arm_stopped(Preset::Chapter, 3, Duration::from_secs(900), Duration::from_secs(1800), |_| Ok(())).unwrap();
        let epoch = control.begin(3);
        assert!(control.bind_job(epoch, 17));
        let revision = control.revision;
        assert_eq!(control.chapter_target(epoch, 17), Some((3, revision)));
        assert_eq!(control.chapter_target(epoch, 18), None);
        assert_eq!(control.chapter_target(epoch.wrapping_add(1), 17), None);
        assert_eq!(control.sample(epoch, 17, 1, Some(4)).unwrap(), Some(revision));
        assert_eq!(control.chapter_target(epoch, 17), None);
    }
    #[test]
    fn short_diagnostic_deadline_expires_once() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set_with_durations(Preset::Minutes15,e,1,1000,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,1,5999,Some(0)),Ok(None));
        assert_eq!(s.sample(e,1,6000,Some(0)),Ok(Some(1)));
        assert_eq!(s.sample(e,1,6001,Some(0)),Ok(None));
    }
    #[test]
    fn every_web_preset_uses_its_requested_active_duration() {
        for (preset, seconds) in [(Preset::Minutes5, 300), (Preset::Minutes10, 600),
            (Preset::Minutes15, 900), (Preset::Minutes30, 1800),
            (Preset::Minutes45, 2700), (Preset::Minutes60, 3600)] {
            let mut s = ActiveSleepControl::default();
            let epoch = s.begin(0); assert!(s.bind_job(epoch, 1));
            s.set(preset, epoch, 1, 1000, 0, |_| Ok(())).unwrap();
            assert_eq!(s.sample(epoch, 1, 1000 + seconds * 1000 - 1, Some(0)), Ok(None));
            assert_eq!(s.sample(epoch, 1, 1000 + seconds * 1000, Some(0)), Ok(Some(1)));
        }
    }
    #[test]
    fn stopped_timer_starts_with_next_job_and_cancel_fences_it() {
        let mut s = ActiveSleepControl::default();
        s.arm_stopped(Preset::Minutes15, 0, Duration::from_secs(5), Duration::from_secs(10), |_| Ok(())).unwrap();
        assert!(s.is_pending());
        assert_eq!(s.remaining(), Some(Duration::from_secs(5)));
        assert!(!s.handoff_sampled(0, None, false).unwrap());
        let epoch = s.begin(0); assert!(s.bind_job(epoch, 7));
        assert_eq!(s.sample(epoch, 7, 4_999, Some(0)), Ok(None));
        assert_eq!(s.remaining(), Some(Duration::from_millis(1)));
        assert_eq!(s.sample(epoch, 7, 5_000, Some(0)), Ok(Some(1)));
        assert_eq!(s.remaining(), None);
        s.arm_stopped(Preset::Minutes15, 0, Duration::from_secs(5), Duration::from_secs(10), |_| Ok(())).unwrap();
        s.cancel(|_| Ok(())).unwrap();
        let next = s.begin(0); assert!(s.bind_job(next, 8));
        assert_eq!(s.sample(next, 8, 99_000, Some(0)), Ok(None));
    }
    #[test]
    fn stopped_chapter_timer_follows_selected_start_chapter() {
        let mut s = ActiveSleepControl::default();
        s.arm_stopped(Preset::Chapter, 0, Duration::from_secs(5), Duration::from_secs(10), |_| Ok(())).unwrap();
        let epoch = s.begin(2); assert!(s.bind_job(epoch, 9));
        assert_eq!(s.sample(epoch, 9, 100, Some(2)), Ok(None));
        assert_eq!(s.sample(epoch, 9, 200, Some(3)), Ok(Some(1)));
    }
    #[test]
    fn stopped_timer_revision_failure_cancels_prior_selection() {
        let mut s = ActiveSleepControl::default();
        s.arm_stopped(Preset::Minutes5, 0, Duration::from_secs(5), Duration::from_secs(10), |_| Ok(())).unwrap();
        assert!(s.arm_stopped(Preset::Minutes10, 0, Duration::from_secs(5), Duration::from_secs(10), |_| Err("bridge".into())).is_err());
        assert!(!s.is_pending()); assert_eq!(s.preset, Some(Preset::Off));
    }
    #[test]
    fn rejects_unqualified_and_old_jobs_without_touching_revision() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(0);
        assert!(s.set(Preset::Minutes15,e,1,10,0, |_| panic!("bridge called")).is_err());
        assert!(s.bind_job(e,1)); assert!(!s.bind_job(e,2));
        s.set(Preset::Minutes15,e,1,100,0, |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,2,u64::MAX,Some(1)),Ok(None));
        assert_eq!(s.revision,1);
        assert!(s.set(Preset::Chapter,e,1,99,0, |_| panic!("stale time")).is_err());
    }
    #[test]
    fn pause_freeze_and_navigation_preserve_active_deadline() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set(Preset::Minutes15,e,1,1000,0, |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,1,301_000,Some(0)),Ok(None));
        assert_eq!(s.remaining(), Some(Duration::from_secs(600)));
        assert_eq!(s.sample(e,1,301_000,Some(0)),Ok(None));
        assert_eq!(s.remaining(), Some(Duration::from_secs(600)));
        assert!(!s.handoff(0, false).unwrap()); assert!(!s.handoff(0, false).unwrap());
        assert_eq!(s.remaining(), Some(Duration::from_secs(600)));
        let n=s.begin(0); assert!(s.bind_job(n,2));
        assert_eq!(s.sample(e,1,999_999,Some(0)),Ok(None));
        assert_eq!(s.sample(n,2,599_999,Some(0)),Ok(None));
        assert_eq!(s.sample(n,2,600_000,Some(0)),Ok(Some(1)));
        assert_eq!(s.sample(n,2,600_001,Some(0)),Ok(None));
    }
    #[test]
    fn stale_finish_and_cancel_during_handoff_do_not_revive_a_timer() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(0); s.bind_job(e,7);
        s.set(Preset::Minutes15,e,7,100,0, |_| Ok(())).unwrap();
        assert!(!s.handoff(0, false).unwrap());
        assert!(!s.finish(e));
        s.cancel(|_| Ok(())).unwrap();
        let n=s.begin(0); assert!(s.bind_job(n,8));
        assert_eq!(s.sample(n,8,900_000,Some(0)),Ok(None));
        s.stop(); assert!(!s.finish(n));
    }
    #[test]
    fn bridge_failure_cancels_timer_and_manual_handoff_moves_the_chapter_target() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(2); s.bind_job(e,3);
        s.set(Preset::Chapter,e,3,10,2, |_| Ok(())).unwrap();
        assert!(s.set(Preset::Minutes30,e,3,20,2, |_| Err("bridge".into())).is_err());
        assert_eq!(s.preset,Some(Preset::Off));
        s.set(Preset::Chapter,e,3,30,2, |_| Ok(())).unwrap();
        assert!(!s.handoff(3, true).unwrap());
        assert_eq!(s.preset, Some(Preset::Chapter));
        assert_eq!(s.sample(e, 3, 31, Some(3)), Ok(None));
        let next = s.begin(3);
        assert!(s.bind_job(next, 4));
        assert_eq!(s.sample(next, 4, 0, Some(3)), Ok(None));
        assert_eq!(s.sample(next, 4, 10, Some(4)), Ok(Some(s.revision)));
        assert!(s.handoff(5, true).unwrap());
        assert_eq!(s.preset, Some(Preset::Off));
        let next = s.begin(5);
        assert!(s.bind_job(next, 10));
        s.set(Preset::Chapter, next, 10, 0, 5, |_| Ok(())).unwrap();
        assert!(s.handoff(6, false).unwrap());
        assert_eq!(s.preset, Some(Preset::Off));
    }
    #[test]
    fn handoff_accounts_fresh_clock_and_fences_old_or_regressed_samples() {
        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set_with_durations(Preset::Minutes15,e,1,100,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,1,1100,None),Ok(None));
        assert!(!s.handoff_sampled(0,Some((e,1,2100)), false).unwrap());
        let next=s.begin(0); assert!(s.bind_job(next,2));
        assert_eq!(s.sample(next,2,2999,None),Ok(None));
        assert_eq!(s.sample(next,2,3000,None),Ok(Some(1)));

        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set_with_durations(Preset::Minutes15,e,1,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,1,4000,None),Ok(None));
        assert!(!s.handoff_sampled(0,Some((e,1,3000)), false).unwrap());
        let next=s.begin(0); assert!(s.bind_job(next,2));
        assert_eq!(s.sample(next,2,999,None),Ok(None));
        assert_eq!(s.sample(next,2,1000,None),Ok(Some(1)));

        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set_with_durations(Preset::Minutes15,e,1,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert!(s.handoff_sampled(0,Some((e,1,5000)), false).unwrap());

        let mut s=ActiveSleepControl::default(); let e=s.begin(0); assert!(s.bind_job(e,1));
        s.set_with_durations(Preset::Minutes15,e,1,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert!(!s.handoff_sampled(0,Some((e,2,5000)), false).unwrap());
        let next=s.begin(0); assert!(s.bind_job(next,3));
        assert_eq!(s.sample(next,3,4999,None),Ok(None));
        assert_eq!(s.sample(next,3,5000,None),Ok(Some(1)));
    }
    #[test]
    fn expiry_racing_navigation_is_consumed_unless_pause_was_observed() {
        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        // A different job cannot acknowledge the expired job's pause.
        s.acknowledge_pause((e,8,1));
        assert!(s.handoff_sampled(0,None, false).unwrap());
        assert!(!s.handoff_sampled(0,None, false).unwrap());

        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        s.acknowledge_pause((e,7,1));
        assert!(!s.handoff_sampled(0,None, false).unwrap());
    }
    #[test]
    fn rearm_or_cancel_fences_a_pending_expiry() {
        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        s.set_with_durations(Preset::Minutes15,e,7,5000,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        s.acknowledge_pause((e,7,1));
        assert!(!s.handoff_sampled(0,None, false).unwrap());
        let e = s.begin(0); assert!(s.bind_job(e, 8));
        assert_eq!(s.sample(e,8,5000,None),Ok(Some(2)));
        s.cancel(|_| Ok(())).unwrap();
        assert!(!s.handoff_sampled(0,None, false).unwrap());
    }
    #[test]
    fn stale_pause_ticket_cannot_acknowledge_a_rearmed_timer() {
        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        let stale = s.pending_expiry().unwrap();
        s.set_with_durations(Preset::Minutes15,e,7,5000,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,10_000,None),Ok(Some(2)));
        s.acknowledge_pause(stale);
        assert!(s.handoff_sampled(0,None, false).unwrap());
    }
    #[test]
    fn failed_pause_can_retry_without_crossing_jobs_or_spamming() {
        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        let now = Instant::now();
        assert_eq!(s.claim_pause_attempt(e,8,now),None);
        assert_eq!(s.claim_pause_attempt(e,7,now),Some(1));
        assert_eq!(s.claim_pause_attempt(e,7,now + Duration::from_millis(499)),None);
        assert_eq!(s.claim_pause_attempt(e,7,now + Duration::from_millis(500)),Some(1));
        let ticket = s.pending_expiry().unwrap();
        s.acknowledge_pause(ticket);
        assert_eq!(s.claim_pause_attempt(e,7,now + Duration::from_secs(1)),None);
    }
    #[test]
    fn cancellation_and_navigation_stop_pending_retries() {
        let mut s = ActiveSleepControl::default();
        let e = s.begin(0); assert!(s.bind_job(e, 7));
        s.set_with_durations(Preset::Minutes15,e,7,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(e,7,5000,None),Ok(Some(1)));
        let now = Instant::now();
        assert_eq!(s.claim_pause_attempt(e,7,now),Some(1));
        assert!(s.handoff_sampled(0,None, false).unwrap());
        assert_eq!(s.claim_pause_attempt(e,7,now + Duration::from_secs(1)),None);
        let next = s.begin(0); assert!(s.bind_job(next,8));
        assert_eq!(s.claim_pause_attempt(next,8,now + Duration::from_secs(1)),None);
        s.set_with_durations(Preset::Minutes15,next,8,0,0,Duration::from_secs(5),Duration::from_secs(10), |_| Ok(())).unwrap();
        assert_eq!(s.sample(next,8,5000,None),Ok(Some(2)));
        s.cancel(|_| Ok(())).unwrap();
        assert_eq!(s.claim_pause_attempt(next,8,now + Duration::from_secs(1)),None);
    }
}
