//! Map AccessKit names and supplementary descriptions to Android node text.

pub fn android_text(label: Option<&str>, description: Option<&str>, state: Option<&str>, sdk: i32)
    -> (Option<String>, Option<String>) {
    let label = label.filter(|text| !text.is_empty());
    let description = description.filter(|text| !text.is_empty());
    let state = state.filter(|text| !text.is_empty());
    if sdk >= 30 {
        let state = match (state, description) {
            (Some(state), Some(description)) if state != description => Some(format!("{state}. {description}")),
            (Some(state), _) => Some(state.to_owned()),
            (None, Some(description)) => Some(description.to_owned()),
            (None, None) => None,
        };
        (label.map(str::to_owned), state)
    } else {
        let name = match (label, description) {
            (Some(label), Some(description)) if label != description => Some(format!("{label}. {description}")),
            (Some(label), _) => Some(label.to_owned()),
            (None, Some(description)) => Some(description.to_owned()),
            (None, None) => None,
        };
        (name, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_android_keeps_name_and_combines_state_and_description() {
        assert_eq!(android_text(Some("Chapter progress"), Some("3 queued"), None, 30),
            (Some("Chapter progress".into()), Some("3 queued".into())));
        assert_eq!(android_text(Some("Details"), Some("Queue information"), Some("Expanded"), 35),
            (Some("Details".into()), Some("Expanded. Queue information".into())));
    }

    #[test]
    fn older_android_includes_description_without_repeating_the_name() {
        assert_eq!(android_text(Some("Chapter progress"), Some("3 queued"), None, 29),
            (Some("Chapter progress. 3 queued".into()), None));
        assert_eq!(android_text(Some("Details"), Some("Details"), Some("Expanded"), 29),
            (Some("Details".into()), None));
        assert_eq!(android_text(None, Some("Hint"), None, 26), (Some("Hint".into()), None));
    }
}
