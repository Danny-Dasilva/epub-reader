//! Deterministic model choice based on installed assets and an on-device probe.
//!
//! A probe measures warmed full-phrase Phonon synthesis and required alignment
//! wall time / generated-audio duration. Values are device observations, not
//! guarantees under thermal load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Leokani,
    Phonon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Auto,
    Prefer(Model),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InstalledModels {
    pub leokani: bool,
    pub phonon: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PhononProbe {
    /// Warm synthesis plus required alignment seconds divided by audio seconds.
    pub real_time_factor: f64,
    /// User's requested playback speed. A faster playback consumes buffered
    /// audio more quickly and must be accounted for when selecting a model.
    pub playback_speed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    UserPreference,
    PreferredAssetsMissing,
    PhononProbePassed,
    PhononProbeUnavailableOrSlow,
    OnlyInstalled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub model: Model,
    pub reason: Reason,
}

/// Choose an installed model. Returns None when neither model is available.
///
/// Auto requires a successful Phonon probe whose adjusted RTF is at most 0.5;
/// this reserves 50% generation headroom at the requested playback rate. The
/// threshold is an initial policy, not a claim of battery life or reliable
/// real-time playback. Invalid/missing probes favor the small model. The UI
/// must still report synthesis underruns and allow a manual preference.
pub fn select(
    preference: Preference,
    installed: InstalledModels,
    probe: Option<PhononProbe>,
) -> Option<Selection> {
    let has = |m| match m {
        Model::Leokani => installed.leokani,
        Model::Phonon => installed.phonon,
    };
    match preference {
        Preference::Prefer(model) if has(model) => Some(Selection {
            model,
            reason: Reason::UserPreference,
        }),
        Preference::Prefer(model) => {
            let fallback = match model {
                Model::Leokani => Model::Phonon,
                Model::Phonon => Model::Leokani,
            };
            has(fallback).then_some(Selection {
                model: fallback,
                reason: Reason::PreferredAssetsMissing,
            })
        }
        Preference::Auto => match (installed.leokani, installed.phonon) {
            (false, false) => None,
            (true, false) => Some(Selection {
                model: Model::Leokani,
                reason: Reason::OnlyInstalled,
            }),
            (false, true) => Some(Selection {
                model: Model::Phonon,
                reason: Reason::OnlyInstalled,
            }),
            (true, true) => {
                let passes = probe.is_some_and(|p| {
                    p.real_time_factor.is_finite()
                        && p.real_time_factor >= 0.
                        && p.playback_speed.is_finite()
                        && p.playback_speed > 0.
                        && p.real_time_factor * p.playback_speed <= 0.5
                });
                Some(if passes {
                    Selection {
                        model: Model::Phonon,
                        reason: Reason::PhononProbePassed,
                    }
                } else {
                    Selection {
                        model: Model::Leokani,
                        reason: Reason::PhononProbeUnavailableOrSlow,
                    }
                })
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auto_requires_measured_headroom_for_phonon() {
        let both = InstalledModels {
            leokani: true,
            phonon: true,
        };
        assert_eq!(
            select(Preference::Auto, both, None).unwrap().model,
            Model::Leokani
        );
        assert_eq!(
            select(
                Preference::Auto,
                both,
                Some(PhononProbe {
                    real_time_factor: 0.24,
                    playback_speed: 2.
                })
            )
            .unwrap()
            .model,
            Model::Phonon
        );
        assert_eq!(
            select(
                Preference::Auto,
                both,
                Some(PhononProbe {
                    real_time_factor: 0.3,
                    playback_speed: 2.
                })
            )
            .unwrap()
            .model,
            Model::Leokani
        );
        assert_eq!(
            select(
                Preference::Auto,
                both,
                Some(PhononProbe {
                    real_time_factor: f64::NAN,
                    playback_speed: 1.
                })
            )
            .unwrap()
            .model,
            Model::Leokani
        );
    }
    #[test]
    fn explicit_override_and_missing_asset_fallback_are_visible() {
        let both = InstalledModels {
            leokani: true,
            phonon: true,
        };
        assert_eq!(
            select(Preference::Prefer(Model::Phonon), both, None)
                .unwrap()
                .reason,
            Reason::UserPreference
        );
        let low_only = InstalledModels {
            leokani: true,
            phonon: false,
        };
        assert_eq!(
            select(Preference::Prefer(Model::Phonon), low_only, None),
            Some(Selection {
                model: Model::Leokani,
                reason: Reason::PreferredAssetsMissing
            })
        );
        assert_eq!(
            select(Preference::Auto, InstalledModels::default(), None),
            None
        );
    }
}
