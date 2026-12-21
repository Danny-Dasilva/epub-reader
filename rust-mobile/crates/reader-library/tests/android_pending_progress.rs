#[path = "../../../apps/android/src/pending_progress.rs"]
mod pending_progress;

use reader_library::{BookEntry, BookFormat, Progress};

#[test]
fn library_refresh_retains_newer_queued_progress_for_the_selected_book() {
    let entry = |id: &str| BookEntry { id: id.into(), title: id.into(), author: String::new(),
        added_at_ms: 0, progress: None, format: BookFormat::Epub };
    let mut entries = vec![entry("a"), entry("b")];
    let progress = Progress {
        #[cfg(feature = "completed-chapter-clock")]
        completed_chapter_ms: None,
        sentence_finished: false, chapter_id: "chapter".into(), sentence_index: 9,
        sentence_text: "Selected sentence.".into(), updated_at_ms: 5 };
    pending_progress::overlay(&mut entries, Some(("b".into(), progress.clone())));
    assert_eq!(entries[0].progress, None);
    assert_eq!(entries[1].progress, Some(progress.clone()));
    pending_progress::overlay(&mut entries, Some(("missing".into(), progress)));
    assert_eq!(entries.len(), 2);
}

#[test]
fn picker_snapshot_is_used_only_if_no_newer_revision_exists() {
    let mut revisions = std::collections::HashMap::new();
    revisions.insert("book".to_string(), 7);
    assert!(pending_progress::revision_is_current(&revisions, "book", Some(7)));
    assert!(!pending_progress::revision_is_current(&revisions, "book", None));
    revisions.insert("book".to_string(), 8);
    assert!(!pending_progress::revision_is_current(&revisions, "book", Some(7)));
    assert!(!pending_progress::revision_is_current(&revisions, "missing", Some(7)));
}
