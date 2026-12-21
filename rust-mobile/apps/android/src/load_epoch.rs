//! Reject stale asynchronous book-load completions after a newer UI action.

#[derive(Default)]
pub struct LoadEpoch(u64);

impl LoadEpoch {
    pub fn begin(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }

    pub fn cancel(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    /// Identity of the current request, for controls derived from its results.
    pub fn current(&self) -> u64 { self.0 }

    pub fn is_current(&self, epoch: u64) -> bool {
        self.0 == epoch
    }
}

#[cfg(test)]
mod tests {
    use super::LoadEpoch;
    use std::sync::{Arc, Mutex, mpsc};

    #[test]
    fn edited_then_restored_search_query_rejects_old_completion() {
        let mut epoch = LoadEpoch::default();
        let old_search = epoch.begin();
        epoch.cancel(); // Edit away from the submitted query.
        epoch.cancel(); // Edit back to the original text.
        assert!(!epoch.is_current(old_search));
        let new_search = epoch.begin();
        assert!(epoch.is_current(new_search));
        assert!(!epoch.is_current(old_search));
    }

    #[test]
    fn late_import_cannot_replace_library_or_newer_load() {
        let mut epoch = LoadEpoch::default();
        let old = epoch.begin();
        epoch.cancel(); // User goes back to the library while parsing.
        let mut visible = "library";
        if epoch.is_current(old) { visible = "old book"; }
        assert_eq!(visible, "library");

        let newer = epoch.begin();
        assert!(!epoch.is_current(old));
        assert!(epoch.is_current(newer));
    }

    #[test]
    fn startup_refresh_is_stale_after_a_load_or_library_request() {
        let mut epoch = LoadEpoch::default();
        assert!(epoch.is_current(0));
        let newer = epoch.begin();
        assert!(!epoch.is_current(0));
        assert!(epoch.is_current(newer));
    }

    #[test]
    fn cancelled_picker_restarts_stale_startup_but_newer_actions_still_win() {
        let mut epoch = LoadEpoch::default();
        let startup = 0;
        let picker = epoch.begin();
        assert!(!epoch.is_current(startup));
        assert!(epoch.is_current(picker));
        // A cancelled picker starts a new library request while the old one
        // remains invalid; a subsequent book open can still supersede it.
        let retry = epoch.begin();
        assert!(!epoch.is_current(startup));
        assert!(!epoch.is_current(picker));
        assert!(epoch.is_current(retry));
        let book = epoch.begin();
        assert!(!epoch.is_current(retry));
        assert!(epoch.is_current(book));
    }

    #[test]
    fn delayed_load_does_not_replace_user_playback_after_navigation() {
        let state = Arc::new(Mutex::new((LoadEpoch::default(), "old book", false)));
        let old = state.lock().unwrap().0.begin();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let worker_state = state.clone();
        let worker = std::thread::spawn(move || {
            ready_tx.send(()).unwrap();
            resume_rx.recv().unwrap();
            let mut state = worker_state.lock().unwrap();
            if state.0.is_current(old) { state.1 = "new book"; }
        });
        ready_rx.recv().unwrap();
        {
            let mut state = state.lock().unwrap();
            state.0.cancel();
            state.2 = true; // User resumed the original book.
        }
        resume_tx.send(()).unwrap();
        worker.join().unwrap();
        let state = state.lock().unwrap();
        assert_eq!(state.1, "old book");
        assert!(state.2);
    }

    #[test]
    fn delayed_library_refresh_cannot_overwrite_a_new_book_or_import() {
        let state = Arc::new(Mutex::new((LoadEpoch::default(), vec!["old"], "library")));
        let refresh = state.lock().unwrap().0.begin();
        let (started_tx, started_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let worker_state = state.clone();
        let worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            resume_rx.recv().unwrap();
            let mut state = worker_state.lock().unwrap();
            if state.0.is_current(refresh) && state.2 == "library" {
                state.1 = vec!["stale result"];
            }
        });
        started_rx.recv().unwrap();
        {
            let mut state = state.lock().unwrap();
            state.0.begin(); // A newer import or book open supersedes the refresh.
            state.1 = vec!["newly imported"];
            state.2 = "reader";
        }
        resume_tx.send(()).unwrap();
        worker.join().unwrap();
        let state = state.lock().unwrap();
        assert_eq!(state.1, vec!["newly imported"]);
        assert_eq!(state.2, "reader");
    }
}
