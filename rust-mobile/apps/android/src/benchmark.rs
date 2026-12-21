//! Optional Android debug benchmark bridge. Never compiled into a normal build.
#[cfg(not(debug_assertions))]
compile_error!("benchmark feature requires an assertion-enabled debug benchmark build");

use gpui_mobile::android::jni as bridge;
use jni::objects::JValue;
use std::sync::{Mutex, OnceLock};
#[path = "benchmark_event_fence.rs"]
mod benchmark_event_fence;
#[cfg(feature = "benchmark-sentence-trace")]
#[path = "sentence_trace.rs"]
mod sentence_trace;
#[cfg(feature = "benchmark-sentence-trace")]
use sha2::{Digest, Sha256};

const CLASS: &str = "dev.gpui.mobile.NarratorBenchmark";
struct Run {
    fence: benchmark_event_fence::EventFence,
    #[cfg(feature = "benchmark-sentence-trace")]
    trace: sentence_trace::SentenceTrace,
}
static ACTIVE: OnceLock<Mutex<Option<Run>>> = OnceLock::new();

pub fn activate(id: String) {
    if let Ok(mut state) = ACTIVE.get_or_init(|| Mutex::new(None)).lock() {
        *state = Some(Run {
            fence: benchmark_event_fence::EventFence::new(id),
            #[cfg(feature = "benchmark-sentence-trace")]
            trace: sentence_trace::SentenceTrace::default(),
        });
    }
}

pub fn current_id() -> Option<String> {
    ACTIVE.get_or_init(|| Mutex::new(None)).lock().ok()?.as_ref().map(|run| run.fence.id().to_owned())
}

/// An asynchronous result must never be attributed to a newer run.
pub fn emit_for(id: &str, event: &str, values: serde_json::Value) {
    emit_selected(Some(id), event, values);
}

/// Emit repeated diagnostics for the originating run without changing the
/// once-per-event contract used by the benchmark controller.
#[cfg(any(feature = "benchmark-active-clock", feature = "benchmark-background-image-batches", feature = "benchmark-leokani-primed-observe", feature = "benchmark-highlight-observe", feature = "benchmark-output-trace", feature = "benchmark-phonon-deferred-windowed", feature = "benchmark-sentence-cache"))]
pub fn emit_repeated_for(id: &str, event: &str, values: serde_json::Value) {
    let allowed = ACTIVE.get_or_init(|| Mutex::new(None)).lock().ok()
        .is_some_and(|state| state.as_ref().is_some_and(|run| run.fence.id() == id));
    if allowed { emit_to_java(id, event, &values); }
}

/// Capture the originating benchmark run before a worker is spawned.
#[cfg(any(feature = "benchmark-leokani-primed-observe", feature = "benchmark-highlight-observe"))]
pub fn trace_run_id() -> Option<String> {
    current_id()
}

/// Associate a worker event with its sentence and original benchmark run.
#[cfg(feature = "benchmark-sentence-trace")]
pub fn trace_sentence(id: &str, event: &str, index: usize, mut values: serde_json::Value) {
    if index >= 64 { return; }
    let Some(object) = values.as_object_mut() else { return; };
    object.insert("sentence_index".into(), index.into());
    let allowed = ACTIVE.get_or_init(|| Mutex::new(None)).lock().ok()
        .is_some_and(|state| state.as_ref().is_some_and(|run| run.fence.id() == id));
    if allowed { emit_to_java(id, &format!("trace_{event}"), &values); }
}

pub fn ready() -> Result<(), String> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        env.call_static_method(
            &class,
            jni::jni_str!("markNativeReady"),
            jni::jni_sig!("()V"),
            &[],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn poll() -> Result<Option<serde_json::Value>, String> {
    bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let value = env
            .call_static_method(
                &class,
                jni::jni_str!("takeCommand"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )
            .and_then(|v| v.l())
            .map_err(|e| e.to_string())?;
        if value.is_null() {
            return Ok(None);
        }
        let text = bridge::get_string(env, &value);
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| e.to_string())
    })
}

/// Emit at most once per run and event, using Android monotonic timestamps.
pub fn emit(event: &str, values: serde_json::Value) {
    emit_selected(None, event, values);
}

fn emit_selected(origin: Option<&str>, event: &str, values: serde_json::Value) {
    let (id, first, trace) = {
        let Ok(mut state) = ACTIVE.get_or_init(|| Mutex::new(None)).lock() else {
            return;
        };
        let Some(run) = state.as_mut() else {
            return;
        };
        let Some(first) = run.fence.claim(origin, event) else { return; };
        #[cfg(feature = "benchmark-sentence-trace")]
        let trace = if cfg!(feature = "benchmark-phonon-pipeline") && event == "alignment_complete" {
            None
        } else { run.trace.observe(event) }.map(|index| {
            let mut data = serde_json::json!({"sentence_index": index});
            if event == "synthesis_start" {
                if let Some(input) = values.get("text").and_then(|v| v.as_str()) {
                    data["text_sha256"] = format!("{:x}", Sha256::digest(input.as_bytes())).into();
                    data["text_bytes"] = input.len().into();
                }
            } else {
                for key in ["model", "samples", "sample_rate", "available", "outcome", "spoken_word_count", "pcm_frames", "word_count", "valid_ranges", "pcm_f32le_sha256"] {
                    if let Some(value) = values.get(key) { data[key] = value.clone(); }
                }
            }
            (format!("trace_{event}"), data)
        });
        #[cfg(not(feature = "benchmark-sentence-trace"))]
        let trace: Option<(String, serde_json::Value)> = None;
        (run.fence.id().to_owned(), first, trace)
    };
    if first { emit_to_java(&id, event, &values); }
    if let Some((trace_event, data)) = trace { emit_to_java(&id, &trace_event, &data); }
}

fn emit_to_java(id: &str, event: &str, values: &serde_json::Value) {
    let _ = bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let run = env.new_string(id).map_err(|e| e.to_string())?;
        let event = env.new_string(event).map_err(|e| e.to_string())?;
        let json = env
            .new_string(values.to_string())
            .map_err(|e| e.to_string())?;
        env.call_static_method(
            &class,
            jni::jni_str!("emit"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"),
            &[
                JValue::Object(&run),
                JValue::Object(&event),
                JValue::Object(&json),
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    });
}
