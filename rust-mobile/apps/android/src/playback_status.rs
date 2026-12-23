//! Status transitions driven by the output clock and the current timeline.

use std::time::{Duration, Instant};
use std::sync::{Arc, atomic::AtomicBool};

pub const APPEARANCE_APPLIED: &str = "Applied imported appearance.";
pub const WORD_TIMING_UNAVAILABLE: &str = "Word highlighting unavailable. Install or update the word-timing model.";
pub const PRELOAD_STOPPED: &str = "Chapter preparation stopped.";
pub const PRELOAD_NEEDS_WORD_TIMING: &str = "Chapter preparation needs the word-timing download.";
pub const PRELOAD_WORD_TIMING_LOAD_FAILED: &str = "Word-timing model could not load. Try downloading it again.";
pub const NO_VOICE_INSTALLED: &str = "No complete speech model installed. Install a voice to start listening.";
pub const WAITING_FOR_AUDIO: &str = "Waiting for audio";
pub const BUFFERING_AUDIO: &str = "Buffering audio";
pub const STARTUP_BUFFER_SECONDS: usize = 6;
pub const PLAYBACK_SPEED_SAVED: &str = "Playback speed saved; applies when playback starts.";
// Confirm that the clock stays at the submitted end through several output
// samples, including short synthesis gaps between streamed chunks.
pub(crate) const PREPARATION_WAIT_DELAY: Duration = Duration::from_millis(500);
const FIRST_AUDIO_WAIT_DELAY: Duration = Duration::from_secs(2);

/// Listening time already collected before the first 2× AudioTrack write.
/// Clamp to the target because the last received PCM chunk may overshoot it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartupBuffer {
    audible_tenths: usize,
}

impl StartupBuffer {
    pub fn from_frames(frames: usize, playback_frames_per_second: usize) -> Self {
        let audible_tenths = frames.saturating_mul(10).checked_div(playback_frames_per_second)
            .unwrap_or(0).min(STARTUP_BUFFER_SECONDS * 10);
        Self { audible_tenths }
    }

    pub fn percent(self) -> u8 {
        (self.audible_tenths * 10 / STARTUP_BUFFER_SECONDS) as u8
    }

    pub fn duration_label(self) -> String {
        format!("{:.1} / {STARTUP_BUFFER_SECONDS} s", self.audible_tenths as f64 / 10.)
    }
}

/// What to tell the reader when playback ends with an error. The log keeps the original.
pub fn playback_problem(error: &str) -> String {
    if error == NO_VOICE_INSTALLED { return error.into(); }
    let has = |parts: &[&str]| parts.iter().any(|part| error.contains(part));
    if error == "no pronounceable text" { "A sentence could not be spoken." }
    else if has(&["unavailable:", "model missing", "Cannot inspect voice files", "was not loaded", "frontend unavailable", "(os error 2)"]) {
        "This voice could not start. Choose another one under Settings, Voice."
    } else if has(&["focus unavailable"]) { "Another app is using the sound. Try again when it has finished." }
    else if has(&["playback service"]) { "Android did not let playback start. Try again." }
    else if has(&["Audio output", "audio output"]) { "The sound output stopped. Try again." }
    else { "Playback stopped because of a problem. Try again, or choose another voice." }.into()
}

/// Both the accessible control identity and its action must describe the
/// current transport operation, including a cancellable startup handoff.
pub fn transport_action(playing: bool, paused: bool, pending: bool) -> (&'static str, &'static str) {
    if playing {
        if paused { ("Resume", "Resume playback") } else { ("Pause", "Pause playback") }
    } else if pending { ("Cancel", "Cancel playback startup") } else { ("Play", "Play") }
}

/// A voice can initialize for stopped preparation or for active playback.
/// Keep the Resume glyph and the explicit Cancel action available as labeled.
pub fn transport_loading(playing: bool, paused: bool, pending: bool, voice_initializing: bool, status: &str) -> bool {
    !paused && (playing || !pending) && (voice_initializing || (playing && status == "Loading voice…"))
}

/// Retry only an unexpectedly stopped preparation while the reader is idle.
pub fn can_retry_preload(status: Option<&str>, playing: bool, installing: bool) -> bool {
    !playing && !installing && status == Some(PRELOAD_STOPPED)
}

/// Direct recovery is safe only for Auto, which can select an installed voice.
/// Explicit voice choices remain under the user's control.
pub fn offers_voice_install(status: &str, auto_voice: bool) -> bool {
    auto_voice && status == NO_VOICE_INSTALLED
}

/// Reject retained accessibility nodes after navigation, installation or an
/// overlay change, even if a later reader happens to show the same message.
pub fn missing_voice_action_allowed(missing: bool, covered: bool, same_book: bool, same_chapter: bool,
    installing: bool, revision: u64, captured_revision: u64) -> bool {
    missing && !covered && same_book && same_chapter && !installing && revision == captured_revision
}

/// Only offer the model installer for warnings that it can address.
pub fn offers_word_timing_download(status: &str) -> bool {
    matches!(status, WORD_TIMING_UNAVAILABLE | PRELOAD_NEEDS_WORD_TIMING | PRELOAD_WORD_TIMING_LOAD_FAILED)
}

/// An installed model cannot be adopted by the already-running audio worker.
pub fn timing_install_needs_restart(playing: bool, session: &Arc<AtomicBool>,
    installed_during: Option<&Arc<AtomicBool>>) -> bool {
    playing && installed_during.is_some_and(|installed| Arc::ptr_eq(installed, session))
}
const CONFIRMATION_DURATION: Duration = Duration::from_secs(2);

/// Detect preparation before first audio and after submitted speech drains.
#[derive(Default)]
pub struct PreparationWait {
    last_frame: Option<u64>,
    stationary_since: Option<Instant>,
}
impl PreparationWait {
    pub fn observe(&mut self, frame: u64, submitted: u64, paused: bool, preparing: bool, now: Instant) -> bool {
        if paused || !preparing || frame < submitted || (submitted == 0 && frame != 0) {
            self.last_frame = None;
            self.stationary_since = None;
            return false;
        }
        if self.last_frame != Some(frame) {
            self.last_frame = Some(frame);
            self.stationary_since = Some(now);
            return false;
        }
        let delay = if submitted == 0 { FIRST_AUDIO_WAIT_DELAY } else { PREPARATION_WAIT_DELAY };
        self.stationary_since.is_some_and(|since| now.saturating_duration_since(since) >= delay)
    }
}

/// Labels that only repeat what the transport button and position already
/// show. Loading, warnings and errors are never in this list.
pub fn shown_by_transport(status: &str) -> Option<&'static str> {
    ["Playing.", "Paused.", "Playback stopped.",
        "Chapter selected. Press Play to begin.", "Sentence selected. Press Play to begin."]
        .into_iter().find(|label| *label == status)
}

pub fn started_status(
    status: &str,
    paused: bool,
    presented_frames: u64,
    has_segment: bool,
) -> Option<&'static str> {
    (!paused && presented_frames > 0 && has_segment && status == "Loading voice…")
        .then_some("Playing.")
}

/// A transport tap may update the ordinary playback label immediately, but
/// must not hide a sentence warning (or an unrelated error) while the watcher
/// waits for the service command and a fresh output-clock sample. Resuming is
/// provisional until the watcher confirms a presented frame and segment.
pub fn manual_change_status(status: &str, paused: bool) -> Option<&'static str> {
    matches!(status, "Loading voice…" | "Playing." | "Paused.")
        .then_some(if paused { "Paused." } else { "Loading voice…" })
}

/// Keep the reader label in step with pause changes initiated by the media
/// session, audio focus or headphone disconnect, while preserving warnings.
pub fn pause_change_status(
    status: &str,
    was_paused: bool,
    paused: bool,
    presented_frames: u64,
    has_segment: bool,
) -> Option<&'static str> {
    if paused == was_paused || !matches!(status, "Loading voice…" | "Playing." | "Paused.") {
        return None;
    }
    if paused {
        Some("Paused.")
    } else if presented_frames > 0 && has_segment {
        Some("Playing.")
    } else {
        Some("Loading voice…")
    }
}

/// Track warnings displayed by the playback watcher. A sentence warning is
/// scoped to the currently presented segment; global warnings take precedence.
/// An unrelated status that replaced our warning remains owned by its caller.
#[derive(Default)]
pub struct WarningStatus {
    displayed: Option<String>,
    segment: Option<String>,
    appearance_confirmation_since: Option<Instant>,
}

impl WarningStatus {
    pub fn update(
        &mut self,
        status: &str,
        global: Option<&str>,
        segment: Option<&str>,
        paused: bool,
        presented_frames: u64,
        has_segment: bool,
    ) -> Option<String> {
        self.update_at(status, global, segment, paused, presented_frames, has_segment, Instant::now())
    }

    fn update_at(
        &mut self,
        status: &str,
        global: Option<&str>,
        segment: Option<&str>,
        paused: bool,
        presented_frames: u64,
        has_segment: bool,
        now: Instant,
    ) -> Option<String> {
        let appearance_confirmation = status == APPEARANCE_APPLIED;
        let confirmation_expired = if appearance_confirmation {
            let since = *self.appearance_confirmation_since.get_or_insert(now);
            now.saturating_duration_since(since) >= CONFIRMATION_DURATION
        } else {
            self.appearance_confirmation_since = None;
            false
        };
        // No sampled segment does not prove the next sentence is aligned:
        // frame zero or a timeline gap can precede its presentation.
        if has_segment {
            self.segment = segment.map(str::to_owned);
        }
        let owned = self.displayed.as_deref() == Some(status);
        let ordinary = matches!(status, "Loading voice…" | "Playing." | "Paused.")
            || appearance_confirmation;
        if !owned && !ordinary {
            self.displayed = None;
            return None;
        }
        let next = global.or(self.segment.as_deref());
        if let Some(warning) = next {
            self.displayed = Some(warning.to_owned());
            return (status != warning).then(|| warning.to_owned());
        }
        self.displayed = None;
        if !owned && !confirmation_expired { return None; }
        let status_after_warning = if paused {
            "Paused."
        } else if presented_frames > 0 && has_segment {
            "Playing."
        } else {
            "Loading voice…"
        };
        (status != status_after_warning).then(|| status_after_warning.to_owned())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn transport_action_tracks_play_pause_and_pending_startup() {
        use super::transport_action;
        assert_eq!(transport_action(false, false, false), ("Play", "Play"));
        assert_eq!(transport_action(false, false, true), ("Cancel", "Cancel playback startup"));
        assert_eq!(transport_action(true, false, true), ("Pause", "Pause playback"));
        assert_eq!(transport_action(true, true, false), ("Resume", "Resume playback"));
    }

    #[test]
    fn only_labels_the_transport_repeats_are_left_out() {
        use super::shown_by_transport;
        assert_eq!(shown_by_transport("Paused."), Some("Paused."));
        for status in ["Loading voice…", "Playback finished.", "A sentence could not be spoken.", super::NO_VOICE_INSTALLED, ""] {
            assert_eq!(shown_by_transport(status), None);
        }
    }

    #[test]
    fn loading_indicator_does_not_mask_pause_or_errors() {
        use super::transport_loading;
        assert!(transport_loading(true, false, false, false, "Loading voice…"));
        assert!(transport_loading(true, false, false, true, "Playing."));
        assert!(transport_loading(false, false, false, true, "Preparing chapter…"));
        assert!(!transport_loading(false, false, true, true, "Preparing chapter…"));
        assert!(!transport_loading(true, true, false, true, "Loading voice…"));
        assert!(!transport_loading(false, false, false, false, "Loading voice…"));
        assert!(!transport_loading(true, false, false, false, "Playing."));
        assert!(!transport_loading(true, false, false, false, "A sentence could not be spoken."));
    }
    #[test]
    fn preload_retry_is_limited_to_the_stopped_idle_state() {
        assert!(super::can_retry_preload(Some(super::PRELOAD_STOPPED), false, false));
        assert!(!super::can_retry_preload(Some(super::PRELOAD_STOPPED), true, false));
        assert!(!super::can_retry_preload(Some(super::PRELOAD_STOPPED), false, true));
        assert!(!super::can_retry_preload(Some(super::PRELOAD_NEEDS_WORD_TIMING), false, false));
        assert!(!super::can_retry_preload(None, false, false));
    }
    use super::{manual_change_status, pause_change_status, started_status, WarningStatus};

    #[test]
    fn timing_download_action_only_follows_relevant_warnings() {
        assert!(super::offers_word_timing_download(super::WORD_TIMING_UNAVAILABLE));
        assert!(super::offers_word_timing_download(super::PRELOAD_NEEDS_WORD_TIMING));
        assert!(super::offers_word_timing_download(super::PRELOAD_WORD_TIMING_LOAD_FAILED));
        assert!(!super::offers_word_timing_download("No word mapping"));
        assert!(!super::offers_word_timing_download("Playing."));
    }
    #[test]
    fn voice_install_action_requires_auto_and_the_missing_voice_status() {
        assert!(super::offers_voice_install(super::NO_VOICE_INSTALLED, true));
        assert!(!super::offers_voice_install(super::NO_VOICE_INSTALLED, false));
        assert!(!super::offers_voice_install(super::WORD_TIMING_UNAVAILABLE, true));
        assert!(!super::offers_voice_install("Playing.", true));
    }
    #[test]
    fn missing_voice_actions_reject_stale_or_covered_controls() {
        use super::missing_voice_action_allowed as allowed;
        assert!(allowed(true, false, true, true, false, 4, 4));
        assert!(!allowed(false, false, true, true, false, 4, 4));
        assert!(!allowed(true, true, true, true, false, 4, 4));
        assert!(!allowed(true, false, false, true, false, 4, 4));
        assert!(!allowed(true, false, true, false, false, 4, 4));
        assert!(!allowed(true, false, true, true, true, 4, 4));
        assert!(!allowed(true, false, true, true, false, 5, 4));
    }
    #[test]
    fn model_install_restart_prompt_is_scoped_to_the_active_session() {
        use std::sync::{Arc, atomic::AtomicBool};
        let session = Arc::new(AtomicBool::new(true));
        let later = Arc::new(AtomicBool::new(true));
        assert!(super::timing_install_needs_restart(true, &session, Some(&session)));
        assert!(!super::timing_install_needs_restart(false, &session, Some(&session)));
        assert!(!super::timing_install_needs_restart(true, &later, Some(&session)));
        assert!(!super::timing_install_needs_restart(true, &session, None));
    }
    #[test]
    fn wait_indicator_requires_stationary_presented_audio_and_preparation() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut state = super::PreparationWait::default();
        assert!(!state.observe(0, 0, false, true, start));
        assert!(!state.observe(10, 10, false, true, start));
        assert!(!state.observe(10, 10, false, true, start + Duration::from_millis(499)));
        assert!(state.observe(10, 10, false, true, start + Duration::from_millis(500)));
        assert!(!state.observe(10, 11, false, true, start + Duration::from_secs(3)));
        assert!(!state.observe(10, 11, false, true, start + Duration::from_secs(7)));
        assert!(!state.observe(11, 11, true, true, start + Duration::from_secs(8)));
        assert!(!state.observe(11, 11, false, true, start + Duration::from_secs(9)));
        assert!(state.observe(11, 11, false, true, start + Duration::from_millis(9500)));
        assert!(!state.observe(11, 11, false, false, start + Duration::from_secs(12)));
        assert!(!state.observe(11, 11, false, true, start + Duration::from_secs(13)));
        assert!(!state.observe(9, 11, false, true, start + Duration::from_secs(16)));
        assert!(!state.observe(1, 0, false, true, start + Duration::from_secs(17)));
        assert!(!state.observe(1, 0, false, true, start + Duration::from_secs(18)));
    }

    #[test]
    fn first_audio_wait_requires_unpaused_preparation_at_frame_zero() {
        let start = std::time::Instant::now();
        let ms = |value| start + std::time::Duration::from_millis(value);
        let mut state = super::PreparationWait::default();
        assert!(!state.observe(0, 0, false, true, ms(0)));
        assert!(!state.observe(0, 0, false, true, ms(1999)));
        assert!(state.observe(0, 0, false, true, ms(2000)));
        assert!(!state.observe(0, 0, true, true, ms(2100)));
        assert!(!state.observe(0, 0, false, true, ms(2200)));
        assert!(state.observe(0, 0, false, true, ms(4200)));
        assert!(!state.observe(0, 80, false, true, ms(4300)));
        assert!(!state.observe(80, 80, false, true, ms(5000)));
        assert!(state.observe(80, 80, false, true, ms(5500)));
    }

    #[test]
    fn manual_pause_and_resume_preserve_warnings_and_unrelated_errors() {
        let mut warning = WarningStatus::default();
        for message in [
            "Some text in this sentence may not be spoken as expected.",
            "Some words in this sentence cannot be highlighted.",
            "Some text in this sentence may not be spoken as expected, and some words cannot be highlighted.",
        ] {
            assert_eq!(warning.update("Playing.", None, Some(message), false, 20, true), Some(message.into()));
            assert_eq!(manual_change_status(message, true), None);
            assert_eq!(warning.update(message, None, Some(message), true, 20, true), None);
            assert_eq!(manual_change_status(message, false), None);
            assert_eq!(warning.update(message, None, None, false, 30, true), Some("Playing.".into()));
        }
        assert_eq!(manual_change_status("Playing.", true), Some("Paused."));
        assert_eq!(manual_change_status("Paused.", false), Some("Loading voice…"));
        assert_eq!(manual_change_status("Playback failed", true), None);
    }

    #[test]
    fn rapid_pause_resume_waits_for_presented_audio_before_playing() {
        let mut status = "Loading voice…";
        for _ in 0..2 {
            status = manual_change_status(status, true).unwrap();
            assert_eq!(status, "Paused.");
            status = manual_change_status(status, false).unwrap();
            assert_eq!(status, "Loading voice…");
        }
        assert_eq!(started_status(status, false, 0, false), None);
        assert_eq!(started_status(status, false, 0, true), None);
        assert_eq!(started_status(status, false, 1, false), None);
        assert_eq!(started_status(status, false, 1, true), Some("Playing."));
    }

    #[test]
    fn appearance_confirmation_does_not_hide_current_or_later_warnings() {
        let start = std::time::Instant::now();
        let mut warnings = WarningStatus::default();
        assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, Some("No mapping"), false, 10, true, start), Some("No mapping".into()));
        assert_eq!(warnings.update_at("No mapping", None, None, false, 20, true, start), Some("Playing.".into()));
        assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, None, false, 20, true, start), None);
        assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, Some("Later warning"), false, 30, true, start), Some("Later warning".into()));
        assert_eq!(warnings.update_at("Could not save theme", None, Some("Later warning"), false, 30, true, start), None);
    }

    #[test]
    fn appearance_confirmation_expires_to_actual_playback_state() {
        let start = std::time::Instant::now();
        for (paused, frames, has_segment, expected) in [
            (false, 10, true, "Playing."),
            (true, 10, true, "Paused."),
            (false, 0, false, "Loading voice…"),
        ] {
            let mut warnings = WarningStatus::default();
            assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, None, paused, frames, has_segment, start), None);
            assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, None, paused, frames, has_segment, start + std::time::Duration::from_millis(1999)), None);
            assert_eq!(warnings.update_at(super::APPEARANCE_APPLIED, None, None, paused, frames, has_segment, start + std::time::Duration::from_secs(2)), Some(expected.into()));
        }
    }

    #[test]
    fn loading_ends_only_after_presented_audio() {
        assert_eq!(started_status("Loading voice…", false, 0, true), None);
        assert_eq!(started_status("Loading voice…", true, 1, true), None);
        assert_eq!(started_status("Loading voice…", false, 1, false), None);
        assert_eq!(
            started_status("Loading voice…", false, 1, true),
            Some("Playing.")
        );
    }

    #[test]
    fn existing_warnings_and_pause_status_remain_visible() {
        assert_eq!(
            started_status("Word highlighting unavailable", false, 20, true),
            None
        );
        assert_eq!(started_status("Paused.", false, 20, true), None);
    }

    #[test]
    fn external_pause_and_resume_follow_the_audio_state() {
        assert_eq!(
            pause_change_status("Playing.", false, true, 100, true),
            Some("Paused.")
        );
        assert_eq!(
            pause_change_status("Paused.", true, false, 100, true),
            Some("Playing.")
        );
        assert_eq!(
            pause_change_status("Paused.", true, false, 0, false),
            Some("Loading voice…")
        );
        assert_eq!(
            pause_change_status("Loading voice…", false, true, 0, false),
            Some("Paused.")
        );
        assert_eq!(
            pause_change_status("Playing.", false, false, 100, true),
            None
        );
    }

    #[test]
    fn external_pause_does_not_erase_warnings_or_errors() {
        assert_eq!(
            pause_change_status("Word highlighting unavailable", false, true, 1, true),
            None
        );
        assert_eq!(
            pause_change_status("Playback failed", true, false, 1, true),
            None
        );
    }

    #[test]
    fn segment_warning_follows_presented_segment_and_clears_to_pause_state() {
        let mut warnings = WarningStatus::default();
        // A preloaded segment cannot warn before the output clock presents it.
        assert_eq!(warnings.update("Loading voice…", None, None, false, 0, false), None);
        assert_eq!(warnings.update("Playing.", None, Some("No word mapping"), false, 20, true), Some("No word mapping".into()));
        assert_eq!(warnings.update("No word mapping", None, Some("No word mapping"), true, 20, true), None);
        assert_eq!(warnings.update("No word mapping", None, None, true, 20, false), None);
        assert_eq!(warnings.update("No word mapping", None, None, true, 30, true), Some("Paused.".into()));
        assert_eq!(warnings.update("Paused.", None, None, true, 30, true), None);
    }

    #[test]
    fn global_warning_wins_and_unrelated_error_is_never_overwritten() {
        let mut warnings = WarningStatus::default();
        assert_eq!(warnings.update("Playing.", Some("No aligner"), Some("No mapping"), false, 1, true), Some("No aligner".into()));
        assert_eq!(warnings.update("No aligner", None, Some("No mapping"), false, 2, true), Some("No mapping".into()));
        assert_eq!(warnings.update("Playback failed", None, Some("No mapping"), false, 3, true), None);
        assert_eq!(warnings.update("Playback failed", None, None, false, 4, true), None);
        assert_eq!(warnings.update("Playing.", None, Some("No mapping"), false, 5, true), Some("No mapping".into()));
        assert_eq!(warnings.update("No mapping", None, None, false, 6, true), Some("Playing.".into()));
    }

    #[test]
    fn playback_errors_are_plain_sentences() {
        let voice = "This voice could not start. Choose another one under Settings, Voice.";
        assert_eq!(super::playback_problem("Phonon model missing. Place the checkpoint in /data/models"), voice);
        assert_eq!(super::playback_problem("Cannot inspect voice files: No such file or directory (os error 2)"), voice);
        assert_eq!(super::playback_problem("Heart voice unavailable: bad graph"), voice);
        assert_eq!(super::playback_problem(super::NO_VOICE_INSTALLED), super::NO_VOICE_INSTALLED);
        assert_eq!(super::playback_problem("no pronounceable text"), "A sentence could not be spoken.");
        assert!(!super::playback_problem("some_internal_name: 42").contains("42"));
    }
}
    #[test]
    fn startup_buffer_reports_listening_time_and_caps_pcm_overshoot() {
        let empty = StartupBuffer::default();
        assert_eq!(empty.percent(), 0);
        assert_eq!(empty.duration_label(), "0.0 / 6 s");
        let partial = StartupBuffer::from_frames(168_600, 48_000);
        assert_eq!(partial.duration_label(), "3.5 / 6 s");
        assert_eq!(partial.percent(), 58);
        let full = StartupBuffer::from_frames(300_000, 48_000);
        assert_eq!(full.duration_label(), "6.0 / 6 s");
        assert_eq!(full.percent(), 100);
    }

