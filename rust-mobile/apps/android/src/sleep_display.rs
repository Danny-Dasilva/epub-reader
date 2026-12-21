//! Formatting for a sleep timer's remaining whole seconds.

pub fn format_remaining(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") }
    else { format!("{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::format_remaining;
    #[test]
    fn formats_minutes_and_hours_without_truncation() {
        assert_eq!(format_remaining(0), "0:00");
        assert_eq!(format_remaining(65), "1:05");
        assert_eq!(format_remaining(3599), "59:59");
        assert_eq!(format_remaining(3600), "1:00:00");
        assert_eq!(format_remaining(3661), "1:01:01");
    }
}
