//! Structural real-model check for a fixed two-word generation-rate fixture.
//! This does not assess acoustic alignment or the Android playback pipeline.
use reader_tts::leokani::{Leokani, WordMapping, map_words_partial};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let model = PathBuf::from(args.next().ok_or("usage: leokani-speed-check MODEL CONFIG")?);
    let config = PathBuf::from(args.next().ok_or("missing model config")?);
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let mut model = Leokani::load(model, config)?;
    let text = "Hello world.";
    let phonemes = "həlˈO wˈɜɹld.";
    let space = phonemes.find(' ').ok_or("invalid fixture")?;
    let mappings = [WordMapping { source_bytes: 0..5, phoneme_bytes: 0..space },
        WordMapping { source_bytes: 6..11, phoneme_bytes: space + 1..phonemes.len() - 1 }];
    let mut previous_samples = usize::MAX;
    for percent in [90, 100, 110, 125, 150] {
        let audio = model.synthesize_phonemes(phonemes, percent as f32 / 100.)?;
        let tokens = audio.token_timings.as_ref().ok_or("missing model timings")?;
        let words = map_words_partial(text, phonemes, audio.pcm.len(), tokens, &mappings)?;
        if audio.pcm.is_empty() || audio.pcm.iter().any(|sample| !sample.is_finite())
            || audio.pcm.len() > previous_samples {
            return Err(format!("invalid audio for fixture at {percent}%").into());
        }
        if words.omitted_source_ranges != 0 || words.words.len() != 2 {
            return Err(format!("incomplete fixture timing at {percent}%").into());
        }
        let mut end = 0;
        for word in &words.words {
            if word.samples.start >= word.samples.end || word.samples.start < end
                || word.samples.end > audio.pcm.len() {
                return Err(format!("invalid fixture timing at {percent}%").into());
            }
            end = word.samples.end;
        }
        println!("speed={percent}% samples={} words={:?}", audio.pcm.len(), words.words);
        previous_samples = audio.pcm.len();
    }
    Ok(())
}
