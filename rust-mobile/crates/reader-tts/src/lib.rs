//! Offline speech synthesis backends.
//!
//! Phonon emits streamed PCM; its public API does not expose word timings.
//! Callers must not treat a synthetic estimate as an aligned timestamp.
use ptts::checkpoint::{Checkpoint, ResolveOptions};
use ptts::preprocess::Lang;
use ptts::synth::{DeviceKind, Quant, Synth};
use std::path::Path;

/// Completed initialization steps, independent of transfer size or elapsed time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadStage {
    pub label: &'static str,
    pub completed: u8,
    pub total: u8,
}

impl LoadStage {
    pub fn percent(self) -> u8 {
        let total = u16::from(self.total.max(1));
        ((u16::from(self.completed.min(self.total)) * 100 + total / 2) / total) as u8
    }
}

pub struct Phonon {
    synth: Synth,
}

impl Phonon {
    /// Load a local Phonon 31m checkpoint once on a background thread.
    pub fn load(path: impl AsRef<Path>) -> ptts::Result<Self> {
        Self::load_reporting(path, |_| {})
    }

    pub fn load_reporting(path: impl AsRef<Path>, mut report: impl FnMut(LoadStage)) -> ptts::Result<Self> {
        report(LoadStage { label: "Loading Phonon checkpoint", completed: 0, total: 3 });
        let checkpoint = Checkpoint::resolve(
            path,
            ResolveOptions {
                quant: Quant::Q80,
                weights: None,
            },
        )?;
        report(LoadStage { label: "Loading Phonon model", completed: 1, total: 3 });
        let mut synth = checkpoint
            .builder(Lang::En)
            .device(DeviceKind::Cpu)
            .build()?;
        report(LoadStage { label: "Loading Phonon voice", completed: 2, total: 3 });
        checkpoint.register_voices(&mut synth);
        Ok(Self { synth })
    }

    pub fn sample_rate(&self) -> u32 {
        self.synth.sample_rate()
    }

    /// Produce mono float PCM in bounded chunks. Returning false cancels generation.
    pub fn stream(&self, text: &str, mut consume: impl FnMut(&[f32]) -> bool) -> ptts::Result<()> {
        for part in self.synth.stream(text)? {
            let part = part?;
            if !consume(&part) {
                break;
            }
        }
        Ok(())
    }
}

pub mod espeak;
mod contextual_the;
mod contextual_it;
mod contextual_has;
mod contextual_article;
mod contextual_to;
pub mod sky_frontend;
pub mod sky_provenance;
pub mod sky_stream;
pub mod sky_timed_stream;
pub mod sky_transcript;
mod sky_math;
pub mod sky_v3;
pub mod leokani;

pub mod transcript;
pub mod chapter_heading;

pub mod selection;

pub mod seams;

pub mod g2p_context;

pub mod chunking;

#[cfg(feature = "kale")]
pub mod kale;
mod lexicon;
pub mod model_timing;
pub mod paradee;
pub mod mesm;
mod paradee_frontend;
mod spoken_forms;
pub use paradee::Paradee;
