//! Chapter boundary fence for Android output and timer edits.
use super::*;
use crate::chapter_sleep_gate::{Boundary, Gate, State, Ticket};
use std::{sync::atomic::Ordering, time::{Duration, Instant}};

const CHAPTER_CLOCK_STALL: Duration = Duration::from_secs(2);
const CHAPTER_DRAIN_CHECK: Duration = Duration::from_millis(350);

fn chapter_position(job: u64, boundary: u64, stagnant_for: Duration) -> Option<u64> {
    let position = position_frames_for_job(job);
    if stagnant_for < CHAPTER_CLOCK_STALL || position.is_some_and(|frame| frame >= boundary) {
        return position;
    }
    let job = i64::try_from(job).ok()?;
    let target = i64::try_from(boundary).ok()?;
    let recovered = bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("confirmChapterDrainForJob"), jni::jni_sig!("(JJ)J"),
            &[JValue::Long(job), JValue::Long(target)])
            .and_then(|value| value.j()).map_err(|e| e.to_string())
    }).ok().is_some_and(|frame| frame == target);
    if recovered {
        log::info!("chapter_drain_recovered job={job} boundary={boundary}");
        Some(boundary)
    } else {
        position
    }
}

fn ticket(job: u64, sleep_epoch: u64, chapter: usize) -> Option<Ticket> {
    let state = sleep_state().lock().ok()?;
    if !state.timer.is_current(sleep_epoch) { return None; }
    let (target, revision) = state.active.chapter_target(state.active_epoch, job)?;
    (target == chapter).then_some(Ticket { job, epoch: sleep_epoch, revision, chapter })
}

fn revision_current(ticket: Ticket) -> bool {
    sleep_state().lock().ok().is_some_and(|state| state.timer.is_current(ticket.epoch)
        && state.active.identity() == Some((state.active_epoch, ticket.job))
        && state.active.revision == ticket.revision)
}

fn pause_acknowledged(ticket: Ticket) -> bool {
    sleep_state().lock().ok().is_some_and(|state| state.timer.is_current(ticket.epoch)
        && state.active.identity() == Some((state.active_epoch, ticket.job))
        && state.active.revision == ticket.revision && state.active.pending_expiry().is_none())
}

fn prepare_short_output(job: u64) -> bool {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("prepareChapterBoundary"),
            jni::jni_sig!("(J)Z"), &[JValue::Long(job as i64)])
            .and_then(|value| value.z()).map_err(|e| e.to_string())
    }).unwrap_or(false)
}

/// Hold the first next-chapter Begin until the prior submitted frames have
/// presented and the revision-qualified pause has been observed and resumed.
/// Unsupported/stalled clocks fall back to the pre-existing best-effort timer.
/// No locks are held while waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldResult { Release, Cancel, Fallback }
fn hold(job: u64, sleep_epoch: u64, chapter: usize, next: usize,
    boundary: u64, alive: &AtomicBool) -> HoldResult {
    let Some(mut ticket) = ticket(job, sleep_epoch, chapter) else { return HoldResult::Release; };
    if cfg!(feature = "benchmark-chapter-fence-fallback") {
        log::info!("experimental_chapter_forced_fallback chapter={chapter}");
        return HoldResult::Fallback;
    }
    if boundary == 0 { return HoldResult::Fallback; }
    let mut gate = Gate::new(job, sleep_epoch);
    let Some(prior) = gate.reserve(boundary) else { return HoldResult::Fallback; };
    if !gate.commit(prior, boundary) || !gate.discover(Boundary {
        chapter, next_chapter: Some(next), frame: boundary,
    }) || !gate.arm(ticket) { return HoldResult::Fallback; }
    log::info!("experimental_chapter_fence_wait boundary={boundary} chapter={chapter} next={next}");
    let mut progress = Instant::now();
    let mut last_frame = 0;
    let mut short_start_prepared = false;
    let mut logged_pause = false;
    loop {
        if !alive.load(Ordering::Acquire) {
            log::info!("experimental_chapter_fence_cancelled chapter={chapter}");
            return HoldResult::Cancel;
        }
        if ticket_for_same_timer(job, sleep_epoch, chapter, ticket).is_none() {
            log::info!("experimental_chapter_fence_timer_changed chapter={chapter}");
            match wait_after_timer_edit(ticket, alive, false) {
                WaitOutcome::Cancelled => return HoldResult::Cancel,
                WaitOutcome::Fallback => return HoldResult::Fallback,
                WaitOutcome::Released => return HoldResult::Release,
                WaitOutcome::Rearmed(next_ticket) if gate.arm(next_ticket) => {
                    log::info!("experimental_chapter_fence_rearmed chapter={chapter}");
                    ticket = next_ticket;
                    progress = Instant::now();
                    continue;
                }
                WaitOutcome::Rearmed(_) => return HoldResult::Fallback,
            }
        }
        let is_paused = paused();
        if is_paused == Some(true) {
            progress = Instant::now();
            // A paused track may need a lower start threshold again after
            // resume; otherwise the short tail can stay queued indefinitely.
            short_start_prepared = false;
            if !logged_pause { log::info!("experimental_chapter_fence_drain_paused chapter={chapter}"); logged_pause = true; }
        }
        if !short_start_prepared && is_paused == Some(false) {
            short_start_prepared = prepare_short_output(job);
        }
        if let Some(frame) = chapter_position(job, boundary, progress.elapsed()) {
            if gate.observe(frame) && frame > last_frame {
                last_frame = frame;
                progress = Instant::now();
            }
        }
        if gate.state() == State::PauseReady {
            let expired = active_millis_for_job(job).and_then(|ms| sleep_state().lock().ok().and_then(|mut state| {
                if !state.timer.is_current(sleep_epoch)
                    || state.active.chapter_target(state.active_epoch, job) != Some((chapter, ticket.revision)) { return None; }
                state.poll_active(sleep_epoch, job, Some(ms), Some((ticket.revision, next)), alive.load(Ordering::Acquire))
            }));
            if expired == Some(ticket.revision) {
                if !gate.request_pause(ticket) { return HoldResult::Fallback; }
                log::info!("experimental_chapter_fence boundary={boundary} chapter={chapter} next={next}");
                match wait_for_pause_and_resume(&mut gate, ticket, alive) {
                    WaitOutcome::Cancelled => return HoldResult::Cancel,
                    WaitOutcome::Fallback => return HoldResult::Fallback,
                    WaitOutcome::Released => return HoldResult::Release,
                    WaitOutcome::Rearmed(next_ticket) if gate.arm(next_ticket) => {
                        log::info!("experimental_chapter_fence_rearmed chapter={chapter}");
                        ticket = next_ticket;
                        progress = Instant::now();
                        continue;
                    }
                    WaitOutcome::Rearmed(_) => return HoldResult::Fallback,
                }
            }
            // A concurrent clock poll may make our sample stale. Retry only
            // while the same timer remains armed; the stall bound below still
            // applies if the job-qualified clock remains unavailable.
            if ticket_for_same_timer(job, sleep_epoch, chapter, ticket).is_none() {
                log::info!("experimental_chapter_fence_timer_changed chapter={chapter}");
                match wait_after_timer_edit(ticket, alive, false) {
                    WaitOutcome::Cancelled => return HoldResult::Cancel,
                    WaitOutcome::Fallback => return HoldResult::Fallback,
                    WaitOutcome::Released => return HoldResult::Release,
                    WaitOutcome::Rearmed(next_ticket) if gate.arm(next_ticket) => {
                        log::info!("experimental_chapter_fence_rearmed chapter={chapter}");
                        ticket = next_ticket;
                        progress = Instant::now();
                        continue;
                    }
                    WaitOutcome::Rearmed(_) => return HoldResult::Fallback,
                }
            }
        }
        if is_paused != Some(true) && progress.elapsed() >= Duration::from_secs(20) {
            log::warn!("Experimental chapter fence clock stalled; using normal timer");
            return HoldResult::Fallback;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

static PREFIX_FINISHED: std::sync::Condvar = std::sync::Condvar::new();

pub fn wait_for_prefix(
    state: std::sync::MutexGuard<'static, SleepState>, job: u64, chapter: usize,
) -> Result<std::sync::MutexGuard<'static, SleepState>, String> {
    if !state.boundary_admission.is_writing(job, chapter) { return Ok(state); }
    // A nonblocking AudioTrack call normally finishes before the next UI
    // frame. Bound the wait even if the platform stalls in that call.
    let (state, _) = PREFIX_FINISHED.wait_timeout_while(state, Duration::from_millis(16), |state|
        state.boundary_admission.is_writing(job, chapter))
        .map_err(|_| "Sleep timer unavailable")?;
    if state.boundary_admission.is_writing(job, chapter) {
        return Err("The next chapter is starting. Try the chapter timer again.".into());
    }
    Ok(state)
}

fn reserve_prefix(job: u64, sleep_epoch: u64, chapter: usize, fallback: bool, alive: &AtomicBool) -> Option<bool> {
    let mut state = sleep_state().lock().ok()?;
    if !alive.load(Ordering::Acquire) || !state.timer.is_current(sleep_epoch) { return None; }
    let armed_chapter = if fallback { None } else {
        state.active.chapter_target(state.active_epoch, job).map(|(chapter, _)| chapter)
    };
    state.boundary_admission.reserve(job, chapter, armed_chapter)
}

/// Measure only a running built-in speaker. An unqualified clock keeps the
/// original sentence padding.
pub fn chapter_silence_budget(job: u64) -> usize {
    bridge::with_env(|env| {
        let class = cached_audio_class()?;
        env.call_static_method(class, jni::jni_str!("chapterSilenceBudget"), jni::jni_sig!("(J)J"),
            &[JValue::Long(job as i64)]).and_then(|value| value.j()).map_err(|error| error.to_string())
    }).ok().and_then(|frames| usize::try_from(frames).ok()).unwrap_or(0)
}

/// Keep metadata and PCM private until AudioTrack accepts its first sample.
/// A zero write leaves the boundary available for arming on the next retry.
pub fn write_prefix(job: u64, sleep_epoch: u64, boundary: Boundary,
    samples: &[f32], alive: &AtomicBool) -> Result<Option<(usize, bool)>, String> {
    let chapter = boundary.chapter;
    let next = boundary.next_chapter.ok_or("Missing next chapter")?;
    let mut fallback = false;
    let mut blocked_at = None;
    let mut last_progress = Instant::now();
    let mut last_frame = position_frames_for_job(job);
    let mut presentation_confirmed = false;
    let mut presentation_timed_out = false;
    let mut short_output_ready = false;
    log::info!("chapter_commit_wait chapter={chapter} boundary={} confirmed_lead={:?}", boundary.frame,
        last_frame.map(|frame| boundary.frame.saturating_sub(frame)));
    #[cfg(feature = "benchmark-chapter-admission-race")]
    let mut probe_pending = true;
    loop {
        if !alive.load(Ordering::Acquire) { return Ok(None); }
        if !fallback {
            match hold(job, sleep_epoch, chapter, next, boundary.frame, alive) {
                HoldResult::Release => {}
                HoldResult::Cancel => return Ok(None),
                HoldResult::Fallback => fallback = true,
            }
        }
        #[cfg(feature = "benchmark-chapter-admission-race")]
        if probe_pending && !fallback {
            probe_pending = false;
            log::info!("experimental_admission_probe_window chapter={chapter}");
            std::thread::sleep(Duration::from_secs(5));
        }
        if !presentation_confirmed && !presentation_timed_out && !fallback {
            let is_paused = paused();
            if is_paused == Some(true) {
                last_progress = Instant::now();
                short_output_ready = false;
            } else if !short_output_ready && is_paused == Some(false) {
                short_output_ready = prepare_short_output(job);
            }
            let frame = chapter_position(job, boundary.frame, last_progress.elapsed());
            if let Some(frame) = frame.filter(|&frame| frame >= boundary.frame) {
                presentation_confirmed = true;
                log::info!("chapter_commit_after_presentation chapter={chapter} boundary={} presented={frame}",
                    boundary.frame);
            } else {
                // At low speeds the queue may drain for several seconds.
                // Bound stalls while allowing an advancing clock to finish.
                if let Some(frame) = frame.filter(|&frame| Some(frame) > last_frame) {
                    last_frame = Some(frame);
                    last_progress = Instant::now();
                }
                if last_progress.elapsed() >= CHAPTER_CLOCK_STALL + CHAPTER_DRAIN_CHECK {
                    log::warn!("chapter_commit_presentation_timeout chapter={chapter} boundary={}", boundary.frame);
                    presentation_timed_out = true;
                } else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
            }
        }
        match reserve_prefix(job, sleep_epoch, chapter, fallback, alive) {
            Some(true) => {}
            Some(false) => {
                log::debug!("chapter timer armed before output chapter={chapter}");
                blocked_at = None;
                continue;
            }
            None if !alive.load(Ordering::Acquire) => return Ok(None),
            None => return Err("Chapter boundary state unavailable".into()),
        }
        let result = bridge::with_env(|env| {
            let class = cached_audio_class()?;
            let data = env.new_float_array(samples.len()).map_err(|e| e.to_string())?;
            data.set_region(env, 0, samples).map_err(|e| e.to_string())?;
            env.call_static_method(class, jni::jni_str!("writeChapterPrefix"), jni::jni_sig!("(J[F)I"),
                &[JValue::Long(job as i64), JValue::Object(&data)])
                .and_then(|value| value.i()).map_err(|e| e.to_string())
        });
        let mut state = sleep_state().lock().map_err(|_| "sleep timer unavailable")?;
        let accepted = matches!(result, Ok(frames) if frames > 0 && frames as usize <= samples.len());
        state.boundary_admission.finish(job, chapter, accepted, presentation_confirmed.then_some(next));
        drop(state);
        PREFIX_FINISHED.notify_all();
        if !alive.load(Ordering::Acquire) { return Ok(None); }
        let frames = usize::try_from(result?).ok().filter(|frames| *frames <= samples.len())
            .ok_or("Audio interrupted or output failed")?;
        if frames > 0 { return Ok(Some((frames, fallback))); }
        let active = active_millis_for_job(job).ok_or("Chapter output clock unavailable")?;
        let stalled_since = *blocked_at.get_or_insert_with(|| {
            log::debug!("chapter output backpressure chapter={chapter} boundary={}", boundary.frame);
            active
        });
        if active.saturating_sub(stalled_since) >= 120_000 { return Err("Chapter output stalled".into()); }
        let retry = bridge::with_env(|env| {
            let class = cached_audio_class()?;
            env.call_static_method(class, jni::jni_str!("awaitChapterOutput"), jni::jni_sig!("()Z"), &[])
                .and_then(|value| value.z()).map_err(|e| e.to_string())
        })?;
        if !retry { return Err("Audio interrupted or output failed".into()); }
    }
}

fn ticket_for_same_timer(job: u64, epoch: u64, chapter: usize, expected: Ticket) -> Option<Ticket> {
    ticket(job, epoch, chapter).filter(|ticket| *ticket == expected)
}

/// A timer edit does not resume an independently paused AudioTrack. Avoid
/// exposing the next chapter until resume, while remaining cancellable and
/// retaining a bounded fallback if the platform stops reporting pause state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WaitOutcome { Cancelled, Released, Fallback, Rearmed(Ticket) }

fn wait_after_timer_edit(previous: Ticket, alive: &AtomicBool, mut observed_pause: bool) -> WaitOutcome {
    let mut last_observation = Instant::now();
    let mut logged_hold = false;
    loop {
        if !alive.load(Ordering::Acquire) { return WaitOutcome::Cancelled; }
        if let Some(rearmed) = ticket(previous.job, previous.epoch, previous.chapter).filter(|next| *next != previous) {
            return WaitOutcome::Rearmed(rearmed);
        }
        match paused() {
            Some(true) => {
                observed_pause = true;
                last_observation = Instant::now();
                if !logged_hold {
                    log::info!("experimental_chapter_fence_edit_held");
                    logged_hold = true;
                }
            }
            Some(false) => {
                if logged_hold { log::info!("experimental_chapter_fence_edit_released"); }
                return WaitOutcome::Released;
            }
            None if !observed_pause => return WaitOutcome::Fallback,
            None if last_observation.elapsed() >= Duration::from_secs(20) => {
                log::warn!("Experimental chapter fence lost pause state after timer change");
                return WaitOutcome::Fallback;
            }
            None => {}
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_pause_and_resume(gate: &mut Gate, ticket: Ticket, alive: &AtomicBool) -> WaitOutcome {
    let mut deadline = Instant::now();
    let mut observed_pause = false;
    loop {
        if !alive.load(Ordering::Acquire) { return WaitOutcome::Cancelled; }
        if !revision_current(ticket) {
            // A timer edit invalidates the pending pause request, but does not
            // itself resume an already-paused AudioTrack. Keep the next Begin
            // private until playback resumes, or the timeline can advance to
            // the next chapter while no next-chapter audio has been played.
            return wait_after_timer_edit(ticket, alive, observed_pause);
        }
        retry_active_sleep_pause(ticket.job, ticket.epoch, alive);
        let pause_state = paused();
        match pause_state {
            Some(true) => {
                deadline = Instant::now();
                if !observed_pause { observed_pause = gate.acknowledge_pause(ticket); }
            }
            Some(false) if observed_pause || pause_acknowledged(ticket) => {
                if !observed_pause { let _ = gate.acknowledge_pause(ticket); }
                let _ = gate.resume(ticket);
                log::info!("experimental_chapter_fence_resumed chapter={}", ticket.chapter);
                return WaitOutcome::Released;
            }
            _ => {}
        }
        if crate::chapter_sleep_gate::pause_observation_stalled(pause_state, deadline.elapsed()) {
            log::warn!("Experimental chapter fence pause state stalled or was not acknowledged");
            return WaitOutcome::Fallback;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
