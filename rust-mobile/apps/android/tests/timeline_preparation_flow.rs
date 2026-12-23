//! Host integration coverage for the states shown by the chapter timeline.
//! Run directly with `rustc --edition=2021 --test` (no Android SDK required).
#[allow(dead_code)]
#[path = "../src/app_update.rs"]
mod app_update;
#[path = "../src/chapter_preload.rs"]
mod chapter_preload;
#[path = "../src/pace_estimate.rs"]
mod pace_estimate;
#[path = "../src/queue_state.rs"]
mod queue_state;
#[path = "../src/sentence_cache.rs"]
mod sentence_cache;
#[allow(dead_code)]
#[path = "../src/sentence_completion.rs"]
mod sentence_completion;
#[allow(dead_code)]
#[path = "../src/sentence_failure.rs"]
mod sentence_failure;
#[path = "../src/timeline_runs.rs"]
mod timeline_runs;

use std::collections::BTreeSet;
use chapter_preload::{ChapterPreload, Outcome};
use timeline_runs::{Input, State, runs, state_at};

#[test]
fn oversized_sentence_is_streamable_and_sets_a_minimum_for_seeks_before_it() {
    let mut scheduler = ChapterPreload::default();
    scheduler.replace(0, 4, 1);
    let long = scheduler.next().unwrap();
    assert_eq!(long.sentence, 1);
    assert!(scheduler.finish(long, Outcome::Oversized { frames: 24_000 * 90, rate: 24_000 }));
    assert_eq!(scheduler.status().waiting, 3);
    assert_eq!(scheduler.status().unavailable, 0);
    assert!(!scheduler.status().cache_full);

    let mut durations = pace_estimate::CachedDurations::default();
    for (&sentence, &(frames, rate)) in scheduler.oversized() {
        assert!(durations.record_cache_limit((0, sentence), frames, rate));
    }
    assert!(durations.record((0, 2), 24_000 * 3, 24_000));
    let selected = durations.in_range(0, 1..4);
    assert_eq!(selected.minimum_remaining(100, None), Some(93));
    assert_eq!(selected.minimum_remaining(200, None), Some(46));
    assert_eq!(selected.minimum_remaining_with_trim(100, None, 60), Some(92));
    assert_eq!(durations.in_range(0, 2..4).minimum_remaining(100, None), None);
    assert_eq!(pace_estimate::format_remaining(100, Some(93)), "at least 1:33");

    scheduler.retry_failures(1, &BTreeSet::from([2]));
    let next = scheduler.next().unwrap();
    assert_eq!(next.sentence, 3);
    assert!(scheduler.finish(next, Outcome::Retained));
    let empty = BTreeSet::new();
    let track = runs(&Input { chapter: 0, total: 4, before: 1, current: 1,
        aligned_retained: &empty, retained: &BTreeSet::from([(0, 2), (0, 3)]), saved: &BTreeSet::new(),
        queue: &queue_state::QueueState::default(), ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: scheduler.unavailable(),
        oversized: &durations.cache_limit_locations(0).collect(), checking_retained: false,
        waiting: &scheduler.waiting_ranges(), prepared_history: &[] });
    assert_eq!(state_at(&track, 1).map(State::seek_label), Some("Too large to cache"));
    assert_eq!(state_at(&track, 2), Some(State::Retained));

    let mut live = durations.cache_limit_minimums();
    assert!(live.is_minimum((0, 1)));
    assert!(!live.is_minimum((0, 2)));
    let mut checked_cache = pace_estimate::CachedDurations::default();
    checked_cache.record((0, 2), 24_000 * 3, 24_000);
    checked_cache.fill_missing_from(live.clone());
    assert_eq!(checked_cache.in_range(0, 1..4).minimum_remaining(200, None), Some(46));
    assert!(live.record((0, 1), 24_000 * 102, 24_000));
    assert!(!live.has_minimums());
    let mut checked_cache = pace_estimate::CachedDurations::default();
    checked_cache.record((0, 2), 24_000 * 3, 24_000);
    checked_cache.fill_missing_from(live);
    assert_eq!(checked_cache.in_range(0, 1..4).estimated_ms(2, None, 200), Some(52_500));

    scheduler.replace(1, 4, 1);
    assert!(scheduler.oversized().is_empty());
}

#[test]
fn chapter_preparation_rotates_far_audio_and_replans_on_seek() {
    use sentence_cache::{CacheKey, PRELOAD_PROTECTED_SENTENCES, RoomInsert, SentenceCache, insert_preload};
    use std::sync::Arc;

    let book = Arc::new(());
    let voice = Arc::new(1);
    let key = |sentence| CacheKey {
        book: Arc::downgrade(&book), voice: voice.clone(), chapter: 0, sentence, input: (),
    };
    let protected = PRELOAD_PROTECTED_SENTENCES;
    let capacity = protected + 2;
    let total = capacity + 12;
    let mut cache = SentenceCache::new(capacity);
    let mut scheduler = ChapterPreload::default();
    scheduler.replace(0, total, 0);
    for sentence in 0..total {
        let ticket = scheduler.next().unwrap();
        assert_eq!(ticket.sentence, sentence);
        assert_eq!(insert_preload(&mut cache, 0, key(sentence), (), 1, 0), RoomInsert::Inserted);
        assert!(scheduler.finish(ticket, Outcome::Retained));
        let retained = cache.keys().map(|key| key.sentence).collect();
        scheduler.reconcile_retained(&retained, protected);
        assert_eq!(scheduler.status().waiting, total - sentence - 1);
    }
    assert!(scheduler.next().is_none());
    let retained: BTreeSet<_> = cache.keys().map(|key| key.sentence).collect();
    assert_eq!(retained, (0..protected).chain(total - 2..total).collect());
    assert_eq!(scheduler.ready(), &retained);

    let mut history = queue_state::AlignmentHistory::default();
    let empty = BTreeSet::new();
    history.observe(0, total, &queue_state::QueueState::default(), &empty);
    assert!(history.observe_prepared_if_current(history.revision(), 0, total, &(0..total).collect()));
    let retained_keys = retained.iter().map(|&sentence| (0, sentence)).collect();
    let track = runs(&Input { chapter: 0, total, before: 0, current: 0,
        aligned_retained: &empty, retained: &retained_keys, saved: &BTreeSet::new(),
        queue: &queue_state::QueueState::default(), ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &[], prepared_history: &history.prepared_ranges(0, 0, total) });
    assert_eq!(state_at(&track, protected - 1), Some(State::Retained));
    assert_eq!(state_at(&track, protected), Some(State::PreparedEarlier));
    assert_eq!(state_at(&track, total - 2), Some(State::Retained));

    assert_eq!(insert_preload(&mut cache, 0, key(0), (), 1, protected), RoomInsert::Inserted);
    scheduler.replan_from(protected, &retained);
    assert_eq!(scheduler.next().unwrap().sentence, protected);
}

#[test]
fn failure_summary_distinguishes_earlier_failures_from_upcoming_failures() {
    let mut scheduler = ChapterPreload::default();
    scheduler.replace(0, 5, 0);
    let first = scheduler.next().unwrap();
    assert!(scheduler.finish(first, Outcome::Unavailable));
    scheduler.replan_from(2, &BTreeSet::new());
    let selected = scheduler.next().unwrap();
    assert_eq!(selected.sentence, 2);
    assert!(scheduler.finish(selected, Outcome::Unavailable));
    assert_eq!(scheduler.unavailable(), &BTreeSet::from([0, 2]));
    let (before, ahead) = timeline_runs::failure_counts(scheduler.unavailable(), 0, 2, 5);
    assert_eq!((before, ahead), (1, 1));
    assert_eq!(timeline_runs::preload_waiting_status(0, None, before, ahead, false, false).as_deref(),
               Some("1 not prepared from here · 1 not prepared earlier"));
    scheduler.replan_from(3, &BTreeSet::new());
    let (before, ahead) = timeline_runs::failure_counts(scheduler.unavailable(), 0, 3, 5);
    assert_eq!((before, ahead), (2, 0));
    scheduler.retry_failures(3, &BTreeSet::from([1, 3, 4]));
    assert!(scheduler.unavailable().is_empty());
    assert_eq!(scheduler.waiting_ranges(), [0..1, 2..3]);
}

#[test]
fn chapter_track_follows_preparation_cache_and_live_handoff() {
    let mut scheduler = ChapterPreload::default();
    scheduler.replace(0, 5, 0);
    let mut retained = BTreeSet::new();
    let aligned = BTreeSet::new();
    let empty_queue = queue_state::QueueState::default();
    let empty = BTreeSet::new();
    let unavailable = BTreeSet::new();
    let first = scheduler.next().unwrap();
    assert_eq!(first.sentence, 0);
    assert!(scheduler.finish(first, Outcome::Retained));
    retained.insert((0, 0));
    let second = scheduler.next().unwrap();
    assert_eq!(second.sentence, 1);
    let waiting = scheduler.waiting_ranges();
    let stopped = runs(&Input { chapter: 0, total: 5, before: 0, current: 0,
        aligned_retained: &aligned, retained: &retained, saved: &BTreeSet::new(),
        queue: &empty_queue, ahead: &empty, fully_submitted: &empty, preparing: Some(second.sentence), unavailable: &unavailable, oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &waiting, prepared_history: &[] });
    assert_eq!(state_at(&stopped, 0), Some(State::Current));
    assert_eq!(state_at(&stopped, 1), Some(State::Preparing));
    assert_eq!(state_at(&stopped, 2), Some(State::Waiting));
    assert_eq!(timeline_runs::count_waiting_in_range(&waiting, 0, 5), 3);

    // Cancellation fences the in-flight preparation; playback takes over.
    scheduler.cancel();
    assert!(!scheduler.finish(second, Outcome::Retained));
    let mut queue = queue_state::QueueState::default();
    queue.queueing_whole((0, 1), true, true);
    queue.queueing((0, 2)); // A streamed chunk is not a completed sentence.
    queue.plan_after((0, 3), 5);
    queue.preparing((0, 3));
    let waiting = queue.waiting.map(|waiting| waiting.start..waiting.end).into_iter().collect::<Vec<_>>();
    let live = runs(&Input { chapter: 0, total: 5, before: 1, current: 1,
        aligned_retained: &aligned,
        retained: &retained, saved: &BTreeSet::new(), queue: &queue, ahead: &empty, fully_submitted: &empty,
        preparing: Some(3), unavailable: &unavailable, oversized: &BTreeSet::new(), checking_retained: false, waiting: &waiting, prepared_history: &[] });
    assert_eq!((0..5).map(|i| state_at(&live, i).unwrap()).collect::<Vec<_>>(),
        vec![State::Played, State::Current, State::Preparing, State::Preparing, State::Waiting]);
    assert_eq!(timeline_runs::count_queued_in_range(&queue.queued, 0, 0, 5), 2);
    let waiting_count = timeline_runs::count_unprepared_waiting(queue.waiting, 0, 0, 5,
        &retained, &queue.queued, &empty);
    let (complete, partial) = queue.buffered_counts(0, 2..5, &empty, &empty);
    assert_eq!(timeline_runs::pinned_queue_status(true, false, waiting_count, complete, partial).as_deref(),
        Some("1 to prepare · 0 queued · 0 sent ahead"));
    assert_eq!(queue.prepared_counts_in_range(0, 0, 5), (1, 1, 1));
    queue.delivered((0, 1));
    assert_eq!(timeline_runs::count_queued_in_range(&queue.queued, 0, 0, 5), 1);
    assert_eq!(queue.prepared_counts_in_range(0, 0, 5), (1, 1, 1));
}

#[test]
fn failed_preparation_is_visible_until_retry_then_becomes_retained() {
    let mut scheduler = ChapterPreload::default();
    scheduler.replace(0, 4, 0);
    let first = scheduler.next().unwrap();
    assert!(scheduler.finish(first, Outcome::Retained));
    let failed = scheduler.next().unwrap();
    assert_eq!(failed.sentence, 1);
    assert!(scheduler.finish(failed, Outcome::Unavailable));

    let mut retained = BTreeSet::from([(0, 0)]);
    let empty = BTreeSet::new();
    let queue = queue_state::QueueState::default();
    let waiting = scheduler.waiting_ranges();
    let track = runs(&Input { chapter: 0, total: 4, before: 0, current: 0,
        aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(),
        queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: scheduler.unavailable(), oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &waiting, prepared_history: &[] });
    assert_eq!(state_at(&track, 1), Some(State::Unavailable));
    assert_eq!(scheduler.status().unavailable, 1);
    assert_eq!(timeline_runs::count_waiting_in_range(&waiting, 0, 4), 2);

    scheduler.prioritize(1);
    let retry = scheduler.next().unwrap();
    assert_eq!(retry.sentence, 1);
    let waiting = scheduler.waiting_ranges();
    let track = runs(&Input { chapter: 0, total: 4, before: 0, current: 0,
        aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(),
        queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: Some(retry.sentence), unavailable: scheduler.unavailable(), oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &waiting, prepared_history: &[] });
    assert_eq!(state_at(&track, 1), Some(State::Preparing));
    assert_eq!(scheduler.status().unavailable, 0);
    assert!(scheduler.finish(retry, Outcome::Retained));
    retained.insert((0, 1));
    let waiting = scheduler.waiting_ranges();
    let track = runs(&Input { chapter: 0, total: 4, before: 0, current: 0,
        aligned_retained: &empty, retained: &retained, saved: &BTreeSet::new(),
        queue: &queue, ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: scheduler.unavailable(), oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &waiting, prepared_history: &[] });
    assert_eq!(state_at(&track, 1), Some(State::Retained));
    assert_eq!(scheduler.status().unavailable, 0);
    assert_eq!(timeline_runs::count_waiting_in_range(&waiting, 0, 4), 2);
}

#[test]
fn blocked_stream_handoff_keeps_preparation_visible_until_completion() {
    use std::sync::{Arc, Mutex, mpsc};
    let queue = Arc::new(Mutex::new(queue_state::QueueState::default()));
    queue.lock().unwrap().preparing((0, 1));
    let worker_queue = Arc::clone(&queue);
    let (registered_tx, registered_rx) = mpsc::channel();
    let (handoff_tx, handoff_rx) = mpsc::sync_channel::<()>(0);
    let worker = std::thread::spawn(move || {
        worker_queue.lock().unwrap().queueing((0, 1));
        registered_tx.send(()).unwrap();
        handoff_tx.send(()).unwrap(); // Models a paused or backpressured handoff.
        worker_queue.lock().unwrap().mark_prepared((0, 1), false, false);
    });
    registered_rx.recv().unwrap();
    {
        let snapshot = queue.lock().unwrap();
        assert_eq!(snapshot.preparing.map(|item| item.key), Some((0, 1)));
        assert_eq!(snapshot.queued.get(&(0, 1)), Some(&1));
        assert_eq!(snapshot.prepared_counts(0), (0, 0));
        let empty = BTreeSet::new();
        let ahead = BTreeSet::from([(0, 1)]);
        let track = runs(&Input { chapter: 0, total: 3, before: 0, current: 0,
            aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(),
            queue: &snapshot, ahead: &ahead, fully_submitted: &empty, preparing: snapshot.preparing.map(|item| item.key.1),
            unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false, waiting: &[], prepared_history: &[] });
        assert_eq!(state_at(&track, 1), Some(State::PartlySent));
        assert_eq!(timeline_runs::count_queued_in_range(&snapshot.queued, 0, 0, 3), 1);
    }
    handoff_rx.recv().unwrap();
    worker.join().unwrap();
    let snapshot = queue.lock().unwrap();
    assert_eq!(snapshot.preparing, None);
    assert_eq!(snapshot.prepared_counts(0), (1, 0));
    let empty = BTreeSet::new();
    let track = runs(&Input { chapter: 0, total: 3, before: 0, current: 0,
        aligned_retained: &empty, retained: &empty, saved: &BTreeSet::new(),
        queue: &snapshot, ahead: &empty, fully_submitted: &empty, preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(),
        checking_retained: false, waiting: &[], prepared_history: &[] });
    assert_eq!(state_at(&track, 1), Some(State::Queued));
}

#[test]
fn stopping_preparation_keeps_existing_queued_audio_visible() {
    let mut queue = queue_state::QueueState::default();
    queue.plan_after((0, 1), 4);
    queue.preparing((0, 1));
    queue.queueing((0, 1));
    queue.clear_preparing();
    assert_eq!(queue.preparing, None);
    assert_eq!(queue.waiting, None);
    assert_eq!(queue.queued.get(&(0, 1)), Some(&1));
    assert_eq!(queue.prepared_counts(0), (0, 0));
}

#[test]
fn narration_passes_a_failed_sentence_and_stops_after_three_in_a_row() {
    const RATE: u32 = 1000;
    let failing = [1, 4, 5, 6];
    let mut queue = queue_state::QueueState::default();
    let mut completion = sentence_completion::SentenceCompletion::default();
    let mut failures = sentence_failure::Failures::default();
    let mut end = 0;
    let mut stopped = None;
    for sentence in 0..8 {
        let key = (0, sentence);
        queue.preparing(key);
        let frames = if !failing.contains(&sentence) {
            queue.queueing_whole(key, true, false);
            2000
        } else if failures.failed(sentence, "mesm-tts input is too long") == sentence_failure::Action::Skip {
            queue.mark_unspoken(key);
            queue.queueing(key);
            sentence_failure::pause(RATE).len() as u64
        } else {
            queue.clear_preparing();
            stopped = Some(sentence);
            break;
        };
        queue.delivered(key);
        completion.begin(key, end);
        end += frames;
    }
    assert_eq!(stopped, Some(6));
    assert_eq!(end, 3 * 2000 + 3 * 300);
    // The failed sentence is over 300 ms after the first one ends.
    completion.observe(2299);
    assert_eq!(*completion.snapshot(), BTreeSet::from([(0, 0)]));
    completion.observe(2300);
    assert_eq!(*completion.snapshot(), BTreeSet::from([(0, 0), (0, 1)]));
    let ready = completion.fully_submitted(2300, end, Some(((0, 5), end)), |key| queue.completion_eligible(key));
    assert_eq!(ready, (2..6).map(|sentence| (0, sentence)).collect());
    let empty = BTreeSet::new();
    assert_eq!(queue.ready_in_range(0, 2, 8, &empty, &ready), 2);
    let track = runs(&Input { chapter: 0, total: 8, before: 2, current: 2,
        aligned_retained: &empty, retained: &empty, saved: &empty, queue: &queue, ahead: &empty, fully_submitted: &ready,
        preparing: None, unavailable: &BTreeSet::new(), oversized: &BTreeSet::new(), checking_retained: false,
        waiting: &[], prepared_history: &[] });
    assert_eq!((1..7).map(|sentence| state_at(&track, sentence).unwrap()).collect::<Vec<_>>(),
        [State::Played, State::Current, State::Queued, State::Unavailable, State::Unavailable, State::Pending]);
}
