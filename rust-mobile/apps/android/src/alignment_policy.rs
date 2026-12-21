//! Lazy optional aligner initialization. Audio remains usable without timings.

pub fn ensure<T>(slot: &mut Option<T>, load: impl FnOnce() -> Result<T, String>) -> Option<String> {
    if slot.is_none() {
        match load() {
            Ok(model) => *slot = Some(model),
            Err(error) => return Some(error),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::ensure;

    #[test]
    fn unavailable_aligner_reports_failure_and_can_be_retried() {
        let mut slot = None;
        assert_eq!(
            ensure(&mut slot, || Err::<u32, _>("unsupported operator".into())),
            Some("unsupported operator".into())
        );
        assert_eq!(slot, None);
        assert_eq!(ensure(&mut slot, || Ok(4)), None);
        assert_eq!(slot, Some(4));
    }

    #[test]
    fn existing_aligner_is_reused_without_reloading() {
        let mut slot = Some(4);
        assert_eq!(ensure(&mut slot, || panic!("already loaded")), None);
        assert_eq!(slot, Some(4));
    }
}
