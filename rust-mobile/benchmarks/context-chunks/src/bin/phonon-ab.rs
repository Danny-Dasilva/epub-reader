use reader_tts::Phonon;
use std::{error::Error,fs,path::Path,time::Instant};
use serde_json::json;
fn main()->Result<(),Box<dyn Error>>{
 let args:Vec<_>=std::env::args().collect();if args.len()!=5{return Err("usage MODEL_DIR FIXTURE OUTPUT MAX_SENTENCES".into());}
 let text=fs::read_to_string(&args[2])?;let mut offset=0;
 let inputs:Vec<_>=text.lines().filter(|l|!l.trim().is_empty()).map(|line|{let start=offset;offset+=line.len()+1;(line,start..start+line.len())}).collect();
 let count:usize=args[4].parse()?;if count==0{return Err("max sentences must be positive".into())} fs::create_dir_all(&args[3])?;
 let start=Instant::now();let tts=Phonon::load(Path::new(&args[1]))?;let load=start.elapsed().as_secs_f64()*1000.;let mut rows=Vec::new();
 for (i,group) in inputs.chunks(count).enumerate(){let utterance=group.iter().map(|x|x.0).collect::<Vec<_>>().join(" ");let start=Instant::now();let mut pcm=Vec::new();let mut first=None;tts.stream(&utterance,|chunk|{if first.is_none()&&!chunk.is_empty(){first=Some(start.elapsed().as_secs_f64()*1000.)}pcm.extend_from_slice(chunk);true})?;let ms=start.elapsed().as_secs_f64()*1000.;let file=format!("{}/chunk-{:02}.wav",args[3],i+1);ptts::wav::write_wav_file(&file,&pcm,tts.sample_rate())?;rows.push(json!({"text":utterance,"source_sentences":group.iter().map(|x|[x.1.start,x.1.end]).collect::<Vec<_>>(),"word_timings":null,"first_pcm_ms":first,"synthesis_ms":ms,"audio_seconds":pcm.len() as f64 / tts.sample_rate() as f64,"wav":file}));}
 println!("{}",serde_json::to_string_pretty(&json!({"model":"phonon-31m-en-q8","load_ms":load,"max_sentences":count,"sample_rate":tts.sample_rate(),"note":"grouped sentences; no word alignment; model-internal chunking may differ","chunks":rows}))?);Ok(())
}
