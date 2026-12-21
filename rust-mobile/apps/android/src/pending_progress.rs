//! Keep an immediately reopened library entry consistent with a queued save.
use reader_library::{BookEntry, Progress};
use std::collections::HashMap;

pub fn overlay(entries: &mut [BookEntry], pending: Option<(String, Progress)>) {
    if let Some((id, progress)) = pending {
        if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
            entry.progress = Some(progress);
        }
    }
}

/// A picker can remain open while the user makes a newer selection. Never
/// apply its earlier snapshot after another save has superseded it.
pub fn revision_is_current(revisions: &HashMap<String, u64>, id: &str, expected: Option<u64>) -> bool {
    expected.is_some() && revisions.get(id).copied() == expected
}
