//! What the reader shows about its own version and updates.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Idle, Checking, Downloading, Ready, Failed }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppUpdate {
    pub version: String,
    pub phase: Phase,
    pub found: String,
    percent: u8,
    pub automatic: bool,
    needs_tap: bool,
    pub needs_permission: bool,
    checked_minutes: Option<u64>,
    message: String,
}

/// Decode AppUpdate.snapshot from the Android side.
pub fn parse(snapshot: &str) -> Option<AppUpdate> {
    let fields: Vec<&str> = snapshot.split('\t').collect();
    let [version, phase, found, percent, automatic, needs_tap, needs_permission, checked, message] = fields[..] else { return None; };
    Some(AppUpdate {
        version: version.into(),
        phase: match phase {
            "idle" => Phase::Idle, "checking" => Phase::Checking, "downloading" => Phase::Downloading,
            "ready" => Phase::Ready, "failed" => Phase::Failed, _ => return None,
        },
        found: found.into(),
        percent: percent.parse::<u8>().ok()?.min(100),
        automatic: automatic == "1",
        needs_tap: needs_tap == "1",
        needs_permission: needs_permission == "1",
        checked_minutes: checked.parse().ok(),
        message: message.into(),
    })
}

impl AppUpdate {
    /// A build that did not come from a release has no newer version to follow.
    pub fn local_build(&self) -> bool { self.version.ends_with("-dev") }

    pub fn busy(&self) -> bool { matches!(self.phase, Phase::Checking | Phase::Downloading) }

    /// Worth a place outside the settings: nothing happens until it is tapped.
    pub fn waits_for_tap(&self) -> bool { self.phase == Phase::Ready && self.needs_tap }

    pub fn status(&self) -> String {
        match self.phase {
            Phase::Checking => "Checking for updates…".into(),
            Phase::Downloading => format!("Downloading {} · {}%", self.found, self.percent),
            Phase::Ready if !self.message.is_empty() => self.message.clone(),
            Phase::Ready if self.needs_tap => format!("{} is ready to install.", self.found),
            Phase::Ready => format!("{} is ready. It installs after you leave the app.", self.found),
            Phase::Failed => format!("Could not update: {}.", self.message.trim_end_matches('.')),
            Phase::Idle => match self.checked_minutes {
                None => "Not checked for updates yet.".into(),
                Some(0) => "Up to date · checked just now".into(),
                Some(minutes @ 1..=59) => format!("Up to date · checked {minutes} min ago"),
                Some(minutes @ 60..=2879) => format!("Up to date · checked {} h ago", minutes / 60),
                Some(minutes) => format!("Up to date · checked {} days ago", minutes / 1440),
            },
        }
    }

    pub fn action(&self) -> Option<String> {
        match self.phase {
            Phase::Checking | Phase::Downloading => None,
            Phase::Ready => Some(format!("Install {}", self.found)),
            Phase::Idle | Phase::Failed => Some("Check now".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(snapshot: &str) -> (String, Option<String>) {
        let update = parse(snapshot).unwrap();
        (update.status(), update.action())
    }

    #[test]
    fn each_state_says_what_happens_next() {
        assert_eq!(shown("0.2.1\tidle\t\t0\t1\t0\t0\t-1\t"), ("Not checked for updates yet.".into(), Some("Check now".into())));
        assert_eq!(shown("0.2.1\tidle\t\t0\t1\t0\t0\t125\t").0, "Up to date · checked 2 h ago");
        assert_eq!(shown("0.2.1\tdownloading\t0.2.2\t45\t1\t0\t0\t3\t"), ("Downloading 0.2.2 · 45%".into(), None));
        assert_eq!(shown("0.2.1\tready\t0.2.2\t100\t1\t0\t0\t0\t"),
            ("0.2.2 is ready. It installs after you leave the app.".into(), Some("Install 0.2.2".into())));
        assert_eq!(shown("0.2.1\tfailed\t\t0\t1\t0\t0\t0\tno internet connection").0, "Could not update: no internet connection.");
    }

    #[test]
    fn only_an_update_that_waits_for_the_reader_leaves_the_settings() {
        assert!(parse("0.2.1\tready\t0.2.2\t100\t0\t1\t0\t0\t").unwrap().waits_for_tap());
        assert!(!parse("0.2.1\tready\t0.2.2\t100\t1\t0\t0\t0\t").unwrap().waits_for_tap());
        assert!(parse("0.2.0-dev\tidle\t\t0\t0\t0\t1\t-1\t").unwrap().local_build());
        assert!(parse("0.2.1\tready\t0.2.2\t100\t1\t1\t1\t0\t").unwrap().needs_permission);
        assert_eq!(parse("0.2.1\tidle"), None);
        assert_eq!(parse("0.2.1\tother\t\t0\t1\t0\t0\t0\t"), None);
    }
}
