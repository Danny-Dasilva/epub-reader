use reader_audio::sleep::EpochTimer;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SleepPreset {
    Off,
    Minutes5,
    Minutes10,
    Minutes15,
    Minutes30,
    Minutes45,
    Minutes60,
    Chapter,
}
pub struct SleepState {
    pub timer: EpochTimer,
    pub preset: SleepPreset,
    pub revision: u64,
    #[cfg(feature = "reader-active-sleep")]
    pub active: crate::active_sleep_control::ActiveSleepControl,
    #[cfg(feature = "reader-active-sleep")]
    pub active_epoch: u64,
    #[cfg(feature = "experimental-chapter-sleep-gate")]
    pub boundary_admission: crate::chapter_sleep_gate::BoundaryAdmission,
}
impl Default for SleepState {
    fn default() -> Self {
        Self {
            timer: EpochTimer::default(),
            preset: SleepPreset::Off,
            revision: 0,
            #[cfg(feature = "reader-active-sleep")]
            active: crate::active_sleep_control::ActiveSleepControl::default(),
            #[cfg(feature = "reader-active-sleep")]
            active_epoch: 0,
            #[cfg(feature = "experimental-chapter-sleep-gate")]
            boundary_admission: crate::chapter_sleep_gate::BoundaryAdmission::default(),
        }
    }
}
impl SleepState {
    /// A job-qualified active clock is sufficient for timed expiry even when
    /// there is no AudioTrack position yet. Chapter may be supplied later by
    /// the presented-segment tracker. An observation made before a timer
    /// edit must not expire the newly selected chapter.
    #[cfg(feature = "reader-active-sleep")]
    pub fn poll_active(&mut self, sleep_epoch: u64, job: u64, ms: Option<u64>,
        chapter: Option<(u64, usize)>, alive: bool) -> Option<u64> {
        if !alive || !self.timer.is_current(sleep_epoch) { return None; }
        let active_epoch = self.active_epoch;
        let chapter = chapter.filter(|(revision, _)| *revision == self.active.revision)
            .map(|(_, chapter)| chapter);
        let expired = ms.and_then(|ms| self.active.sample(active_epoch, job, ms, chapter).ok().flatten());
        if expired.is_some() { self.preset = SleepPreset::Off; }
        expired
    }
    pub fn set(
        &mut self,
        preset: SleepPreset,
        chapter: usize,
        update_revision: impl FnOnce(u64) -> Result<(), String>,
    ) -> Result<(), String> {
        self.revision = self.revision.wrapping_add(1);
        if let Err(error) = update_revision(self.revision) {
            self.timer.cancel();
            self.preset = SleepPreset::Off;
            return Err(error);
        }
        let result = match preset {
            SleepPreset::Off => {
                self.timer.cancel();
                Ok(())
            }
            SleepPreset::Minutes5 => self.timer.after(self.timer.latest_frame(), 24_000, 5 * 60 * 1000),
            SleepPreset::Minutes10 => self.timer.after(self.timer.latest_frame(), 24_000, 10 * 60 * 1000),
            SleepPreset::Minutes15 => self.timer.after(self.timer.latest_frame(), 24_000, 15 * 60 * 1000),
            SleepPreset::Minutes30 => self.timer.after(self.timer.latest_frame(), 24_000, 30 * 60 * 1000),
            SleepPreset::Minutes45 => self.timer.after(self.timer.latest_frame(), 24_000, 45 * 60 * 1000),
            SleepPreset::Minutes60 => self.timer.after(self.timer.latest_frame(), 24_000, 60 * 60 * 1000),
            SleepPreset::Chapter => {
                self.timer.at_chapter_end(chapter);
                Ok(())
            }
        };
        if let Err(error) = result {
            self.timer.cancel();
            self.preset = SleepPreset::Off;
            return Err(error.into());
        }
        self.preset = preset;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "reader-active-sleep")]
    #[test]
    fn an_observation_from_before_a_timer_edit_cannot_expire_the_new_chapter() {
        use crate::active_sleep_control::Preset;

        let mut state = SleepState::default();
        let epoch = state.timer.begin();
        state.active_epoch = state.active.begin(1);
        assert!(state.active.bind_job(state.active_epoch, 7));
        let previous_revision = state.active.revision;
        state.active.set(Preset::Chapter, state.active_epoch, 7, 300, 2, |_| Ok(())).unwrap();
        state.preset = SleepPreset::Chapter;
        let revision = state.active.revision;

        assert_eq!(state.poll_active(epoch, 7, Some(310), Some((previous_revision, 1)), true), None);
        assert_eq!(state.preset, SleepPreset::Chapter);
        assert_eq!(state.poll_active(epoch, 7, Some(320), Some((revision, 2)), true), None);
        assert_eq!(state.poll_active(epoch, 7, Some(330), Some((revision, 3)), true), Some(revision));
        assert_eq!(state.preset, SleepPreset::Off);
    }

    #[test]
    fn revision_failure_cancels_existing_timer_and_never_arms_new_one() {
        let mut state = SleepState::default();
        let epoch = state.timer.begin();
        state.set(SleepPreset::Chapter, 3, |_| Ok(())).unwrap();
        assert!(state
            .set(SleepPreset::Minutes15, 3, |_| Err(
                "bridge unavailable".into()
            ))
            .is_err());
        assert_eq!(state.preset, SleepPreset::Off);
        assert!(!state.timer.tick(epoch, u64::MAX, 4));
        state.set(SleepPreset::Chapter, 3, |_| Ok(())).unwrap();
        assert!(state.timer.tick(epoch, 1, 4));
    }
}
