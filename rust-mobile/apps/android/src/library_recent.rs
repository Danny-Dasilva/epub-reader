//! Select the most recently saved reading position without reordering the library.
pub fn most_recent<T>(entries: &[T], timestamp: impl Fn(&T) -> Option<u64>) -> Option<&T> {
    let mut latest: Option<(&T, u64)> = None;
    for entry in entries {
        let Some(time) = timestamp(entry).filter(|time| *time > 0) else { continue; };
        if latest.as_ref().is_none_or(|(_, best)| time > *best) { latest = Some((entry, time)); }
    }
    latest.map(|(entry, _)| entry)
}

pub fn relative_time(now_ms: u64, saved_ms: u64) -> String {
    let seconds = now_ms.saturating_sub(saved_ms) / 1000;
    let (value, unit) = if seconds < 60 { return "Just now".into(); }
        else if seconds < 3600 { (seconds / 60, "minute") }
        else if seconds < 86_400 { (seconds / 3600, "hour") }
        else if seconds < 7 * 86_400 { (seconds / 86_400, "day") }
        else if seconds < 30 * 86_400 { (seconds / (7 * 86_400), "week") }
        else { (seconds / (30 * 86_400), "month") };
    format!("{value} {unit}{} ago", if value == 1 { "" } else { "s" })
}

/// Keep an in-memory preview while its background save is pending. Neither
/// source may supply a preview for a different reading position.
pub fn matching_preview<'a, T>(pending: Option<&'a T>, stored: Option<&'a T>,
    matches: impl Fn(&T) -> bool) -> Option<&'a T> {
    pending.filter(|value| matches(value)).or_else(|| stored.filter(|value| matches(value)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chooses_latest_saved_position_and_preserves_first_on_ties() {
        let entries = [("unread", None), ("old", Some(10)), ("new", Some(20)), ("tie", Some(20))];
        assert_eq!(most_recent(&entries, |entry| entry.1).map(|entry| entry.0), Some("new"));
    }
    #[test]
    fn ignores_missing_and_zero_timestamps() {
        let entries = [("unknown", Some(0)), ("unread", None)];
        assert_eq!(most_recent(&entries, |entry| entry.1), None);
        assert_eq!(most_recent::<(&str, Option<u64>)>(&[], |entry| entry.1), None);
    }
    #[test]
    fn relative_time_handles_boundaries_and_future_clock_skew() {
        assert_eq!(relative_time(0, 10), "Just now");
        assert_eq!(relative_time(59_000, 0), "Just now");
        assert_eq!(relative_time(60_000, 0), "1 minute ago");
        assert_eq!(relative_time(7_200_000, 0), "2 hours ago");
        assert_eq!(relative_time(7 * 86_400_000, 0), "1 week ago");
        assert_eq!(relative_time(60 * 86_400_000, 0), "2 months ago");
    }
    #[test]
    fn pending_preview_survives_a_stale_disk_snapshot() {
        assert_eq!(matching_preview(Some(&7), Some(&6), |value| *value == 7), Some(&7));
        assert_eq!(matching_preview(Some(&6), Some(&7), |value| *value == 7), Some(&7));
        assert_eq!(matching_preview(Some(&6), Some(&5), |value| *value == 7), None);
        assert_eq!(matching_preview(None, Some(&7), |value| *value == 7), Some(&7));
    }
}
