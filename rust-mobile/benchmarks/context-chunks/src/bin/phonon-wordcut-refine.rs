//! Offline two-pass alignment experiment. The first pass proposes transcript
//! cuts; bounded second-pass calls re-align the unchanged PCM around those
//! cuts. A first-pass mistake can poison every local result. Not for playback.
use reader_align::{merge_display_intervals, windowed_experiment, SpokenWord, Wav2VecAligner, WordAlignment};
use reader_tts::transcript::normalize_with_source_ranges;
use serde_json::{json, Value};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 { return Err("usage: phonon-wordcut-refine CTC_ONNX VOCAB CASE_JSON...".into()); }
    let mut aligner = Wav2VecAligner::load(&args[0], &args[1])?;
    let mut cases = Vec::new();
    for path in &args[2..] {
        let data: Value = serde_json::from_slice(&std::fs::read(path)?)?;
        for case in data["cases"].as_array().ok_or("missing cases")? {
            let text = case["text"].as_str().ok_or("missing text")?;
            let pcm_path = case["pcm_path"].as_str().ok_or("missing pcm")?;
            let bytes = std::fs::read(pcm_path)?;
            if bytes.len() % 4 != 0 || bytes.len() > 24_000 * 40 * 4 { return Err("invalid PCM".into()); }
            let pcm: Vec<_> = bytes.chunks_exact(4).map(|x| f32::from_le_bytes(x.try_into().unwrap())).collect();
            let words: Vec<_> = normalize_with_source_ranges(text)?.into_iter().map(|w| SpokenWord { spoken:w.spoken, source:w.source }).collect();
            let start = Instant::now();
            let reference = windowed_experiment::run_full_up_to_40_seconds(&mut aligner, &pcm, &words, || false)?;
            let reference_ms = start.elapsed().as_secs_f64() * 1000.;
            let start = Instant::now();
            let coarse = windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?;
            let first_pass_ms = start.elapsed().as_secs_f64() * 1000.;
            let start = Instant::now();
            let (refined, segments) = refine(&mut aligner, &pcm, &words, &coarse.words)?;
            let second_pass_ms = start.elapsed().as_secs_f64() * 1000.;
            let r = merge_display_intervals(&reference.words)?;
            let c = merge_display_intervals(&coarse.words)?;
            let f = merge_display_intervals(&refined)?;
            if r.len() != c.len() || r.len() != f.len() { return Err("display word count differs".into()); }
            let compare = |candidate: &[reader_align::DisplayWordAlignment]| -> Value {
                let diffs: Vec<f64> = r.iter().zip(candidate).flat_map(|(a,b)| [(a.start_seconds-b.start_seconds).abs()*1000., (a.end_seconds-b.end_seconds).abs()*1000.]).collect();
                json!({"mean_abs_ms":diffs.iter().sum::<f64>() / diffs.len() as f64,"max_abs_ms":diffs.iter().copied().fold(0_f64,f64::max),"above_80_ms":diffs.iter().filter(|v| **v > 80.000001).count(),"boundaries":diffs.len()})
            };
            let details: Vec<_> = r.iter().zip(&c).zip(&f).map(|((a,b),d)| json!({"source":[a.source.start,a.source.end],"full":[a.start_seconds,a.end_seconds],"coarse":[b.start_seconds,b.end_seconds],"refined":[d.start_seconds,d.end_seconds]})).collect();
            cases.push(json!({"text":text,"pcm_path":pcm_path,"samples":pcm.len(),"reference_ms":reference_ms,"first_pass_ms":first_pass_ms,"second_pass_ms":second_pass_ms,"segments":segments,"coarse":compare(&c),"refined":compare(&f),"words":details}));
        }
    }
    println!("{}", json!({"comparison":"full CTC estimate, not human labels","cases":cases}));
    Ok(())
}

fn refine(aligner: &mut Wav2VecAligner, pcm: &[f32], words: &[SpokenWord], coarse: &[WordAlignment]) -> Result<(Vec<WordAlignment>, Vec<Value>), Box<dyn Error>> {
    if words.len() != coarse.len() || words.is_empty() { return Err("bad coarse alignment".into()); }
    let mut cuts = vec![(0usize,0usize)];
    let mut first_word = 0usize;
    let mut first_frame = 0usize;
    let target = 24_000 * 8;
    while pcm.len() - first_frame > 24_000 * 12 {
        // Cuts are midpoints between estimated adjacent words, never within
        // one display source range. No silence is assumed or inserted.
        let candidates = (first_word+1..words.len()).filter(|&i| words[i-1].source != words[i].source).filter_map(|i| {
            let t = (coarse[i-1].end_seconds + coarse[i].start_seconds) / 2.;
            let frame = (t * 24_000.).round() as usize;
            (frame > first_frame + 24_000 * 3 && frame < pcm.len() && frame - first_frame < 24_000 * 19)
                .then_some((i,frame))
        });
        let (next_word,next_frame) = candidates.min_by_key(|&(_, f)| (f-first_frame).abs_diff(target)).ok_or("no safe experimental cut")?;
        cuts.push((next_word,next_frame));
        first_word = next_word;
        first_frame = next_frame;
    }
    cuts.push((words.len(),pcm.len()));
    let mut output=Vec::new();
    let mut segments=Vec::new();
    for pair in cuts.windows(2) {
        let (a,begin) = pair[0]; let (b,end) = pair[1];
        if a>=b || end<=begin || end-begin>24_000*20 {return Err("invalid proposed cut".into());}
        let local = aligner.align_24khz(&pcm[begin..end], &words[a..b])?;
        segments.push(json!({"word_start":a,"word_end":b,"frame_start":begin,"frame_end":end}));
        output.extend(local.into_iter().map(|mut w| {w.start_seconds+=begin as f64/24_000.;w.end_seconds+=begin as f64/24_000.;w}));
    }
    Ok((output,segments))
}
