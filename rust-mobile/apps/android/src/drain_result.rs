//! Preserve cancellation while reporting output-drain failure as an error.
pub fn combine(
    alive: bool,
    finished: bool,
    error: Option<String>,
    stop_error: Option<String>,
) -> (bool, Option<String>) {
    let error = if alive {
        match (error, stop_error) {
            (Some(previous), Some(stop)) => Some(format!("{previous}; {stop}")),
            (None, Some(stop)) => Some(stop),
            (previous, None) => previous,
        }
    } else {
        error
    };
    (finished && error.is_none(), error)
}

#[cfg(test)]
mod tests {
    use super::combine;
    #[test]
    fn failure_does_not_claim_finished_or_discard_prior_synthesis_error() {
        assert_eq!(combine(true, true, None, Some("drain".into())), (false, Some("drain".into())));
        assert_eq!(combine(true, false, Some("synthesis".into()), Some("drain".into())),
            (false, Some("synthesis; drain".into())));
        assert_eq!(combine(true, true, None, None), (true, None));
    }
    #[test]
    fn cancellation_does_not_turn_expected_stop_failure_into_error() {
        assert_eq!(combine(false, false, None, Some("drain".into())), (false, None));
    }
}
