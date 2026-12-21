//! Bounded association of diagnostic producer events in one playback run.

const MAX_SENTENCES: usize = 64;

#[derive(Default)]
pub struct SentenceTrace {
    next: usize,
    current: Option<usize>,
}

impl SentenceTrace {
    /// Producer events are emitted sequentially by the sentence synthesis worker.
    /// A missing completion remains missing; it is never attributed to a later
    /// sentence. No trace events are emitted after the bound is reached.
    pub fn observe(&mut self, event: &str) -> Option<usize> {
        match event {
            "synthesis_start" => {
                if self.next >= MAX_SENTENCES {
                    self.current = None;
                    return None;
                }
                let index = self.next;
                self.next += 1;
                self.current = Some(index);
                Some(index)
            }
            "synthesis_complete" | "alignment_complete" => self.current,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_sentence_order_and_ignores_unrelated_events() {
        let mut trace = SentenceTrace::default();
        assert_eq!(trace.observe("synthesis_complete"), None);
        assert_eq!(trace.observe("synthesis_start"), Some(0));
        assert_eq!(trace.observe("first_pcm"), None);
        assert_eq!(trace.observe("synthesis_complete"), Some(0));
        assert_eq!(trace.observe("alignment_complete"), Some(0));
        assert_eq!(trace.observe("synthesis_start"), Some(1));
        assert_eq!(trace.observe("alignment_complete"), Some(1));
    }

    #[test]
    fn limits_all_event_types_after_sixty_four_sentences() {
        let mut trace = SentenceTrace::default();
        for index in 0..MAX_SENTENCES {
            assert_eq!(trace.observe("synthesis_start"), Some(index));
            assert_eq!(trace.observe("synthesis_complete"), Some(index));
        }
        assert_eq!(trace.observe("synthesis_start"), None);
        assert_eq!(trace.observe("synthesis_complete"), None);
        assert_eq!(trace.observe("alignment_complete"), None);
    }
}
