//! Offline-only comparison; full CTC is an estimate, not an acoustic label.
use reader_align::{SpokenWord, Wav2VecAligner, windowed_experiment};
use reader_tts::{Phonon, transcript::normalize_with_source_ranges};
use serde_json::json;
use std::{error::Error, time::Instant};
fn main() -> Result<(), Box<dyn Error>> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.len() < 5 {
        return Err(
            "usage: phonon-windowed-alignment MODEL_DIR CTC_ONNX VOCAB PCM_DIR TEXT...".into(),
        );
    }
    std::fs::create_dir_all(&a[3])?;
    let voice = Phonon::load(&a[0])?;
    if voice.sample_rate() != 24_000 {
        return Err("expected 24 kHz".into());
    }
    let mut aligner = Wav2VecAligner::load(&a[1], &a[2])?;
    let replay = std::env::var_os("PHONON_WINDOW_REPLAY").is_some();
    let mut cases = Vec::new();
    for (i, text) in a[4..].iter().enumerate() {
        let words: Vec<_> = normalize_with_source_ranges(text)?
            .into_iter()
            .map(|w| SpokenWord {
                spoken: w.spoken,
                source: w.source,
            })
            .collect();
        let path = std::path::Path::new(&a[3]).join(format!("case-{i}.f32le"));
        let mut pcm = Vec::new();
        if replay {
            let b = std::fs::read(&path)?;
            if b.len() % 4 != 0 {
                return Err("invalid PCM length".into());
            }
            pcm.extend(
                b.chunks_exact(4)
                    .map(|x| f32::from_le_bytes(x.try_into().unwrap())),
            );
        } else {
            voice.stream(text, |chunk| {
                pcm.extend_from_slice(chunk);
                true
            })?;
            std::fs::write(
                &path,
                pcm.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>(),
            )?;
        }
        let mut cancel_checks = 0;
        let cancelled = windowed_experiment::run(&mut aligner, &pcm, &words, true, || {
            cancel_checks += 1;
            cancel_checks == 2
        });
        if cancelled.is_ok() {
            return Err("cancellation between windows was not honored".into());
        }
        if pcm.len() > 24_000 * 30 {
            let started = Instant::now();
            let result = windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?;
            cases.push(json!({"text":text,"pcm_path":path,"samples":pcm.len(),"frames":result.frames,"vocab":result.vocab,"windowed_ms":started.elapsed().as_secs_f64()*1000.,"oracle":null,"words":words.iter().zip(&result.words).map(|(word, w)|json!({"spoken":word.spoken,"source":[word.source.start,word.source.end],"window_start":w.start_seconds,"window_end":w.end_seconds})).collect::<Vec<_>>() }));
            continue;
        }
        let start = Instant::now();
        let full = windowed_experiment::run(&mut aligner, &pcm, &words, false, || false)?;
        let full_ms = start.elapsed().as_secs_f64() * 1000.;
        if pcm.len() <= 24_000 * 20 {
            let production = aligner.align_24khz(&pcm, &words)?;
            if production
                .iter()
                .zip(&full.words)
                .any(|(a, b)| a.start_seconds != b.start_seconds || a.end_seconds != b.end_seconds)
            {
                return Err("full oracle differs from shipping alignment".into());
            }
        }
        let start = Instant::now();
        let windowed = windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?;
        let windowed_ms = start.elapsed().as_secs_f64() * 1000.;
        if full.frames != windowed.frames || full.vocab != windowed.vocab {
            return Err("output shape mismatch".into());
        }
        let max_logit_delta = full
            .scores
            .iter()
            .zip(&windowed.scores)
            .map(|(a, b)| (a - b).abs())
            .fold(0_f32, f32::max);
        let data:Vec<_>=words.iter().zip(full.words.iter()).zip(windowed.words.iter()).map(|((word, f), w)|json!({"spoken":word.spoken,"source":[word.source.start,word.source.end],"full_start":f.start_seconds,"full_end":f.end_seconds,"window_start":w.start_seconds,"window_end":w.end_seconds,"start_delta_ms":(w.start_seconds-f.start_seconds)*1000.,"end_delta_ms":(w.end_seconds-f.end_seconds)*1000.})).collect();
        cases.push(json!({"text":text,"pcm_path":path,"samples":pcm.len(),"frames":full.frames,"vocab":full.vocab,"full_ms":full_ms,"windowed_ms":windowed_ms,"max_logit_delta":max_logit_delta,"words":data}));
    }
    println!(
        "{}",
        json!({"sample_rate":24000,"window_seconds":10,"context_seconds":2,"hop_seconds":6,"replay":replay,"cases":cases})
    );
    Ok(())
}
