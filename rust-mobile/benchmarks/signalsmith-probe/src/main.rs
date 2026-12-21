//! Offline mono f32 Signalsmith streaming probe. No reader integration.
use signalsmith_stretch::Stretch;
use std::{env, fs, io::{self, Write}, time::Instant};

const SAMPLE_RATE: u32 = 24_000;
const CHUNK: usize = 480;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let input_path = args.next().ok_or("usage: probe INPUT.f32 OUTPUT.f32 RATE1 RATE2 RATE3")?;
    let output_path = args.next().ok_or("missing output")?;
    let mut rates = [0u32; 3];
    for rate in &mut rates {
        *rate = args.next().ok_or("missing rate")?.parse()?;
        if ![50, 100, 150, 200].contains(rate) { return Err("unsupported test rate".into()); }
    }
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let bytes = fs::read(&input_path)?;
    if bytes.len() % 4 != 0 { return Err("invalid float buffer".into()); }
    let source: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    if source.iter().any(|x| !x.is_finite()) { return Err("nonfinite input".into()); }
    let splits = [0, source.len() / 3 / CHUNK * CHUNK, 2 * source.len() / 3 / CHUNK * CHUNK, source.len()];
    if splits[1] == 0 || splits[1] >= splits[2] || splits[2] >= splits[3] { return Err("input too short".into()); }
    let mut stretch = Stretch::preset_default(1, SAMPLE_RATE);
    let input_latency = stretch.input_latency();
    let output_latency = stretch.output_latency();
    if source.len() < input_latency { return Err("input too short for preroll".into()); }
    let start = Instant::now();
    stretch.seek(&source[..input_latency], f64::from(rates[0]) / 100.0);
    let mut raw = Vec::new();
    let mut frame = 0usize;
    let mut phase = 0usize;
    let mut remainder = 0usize;
    let mut events = Vec::new();
    let mut expected = 0usize;
    while frame < source.len() {
        if frame == splits[phase] {
            events.push((frame, rates[phase], expected));
        }
        let end = (frame + CHUNK).min(splits[phase + 1]);
        let frames = end - frame;
        let numerator = frames * 100 + remainder;
        let count = numerator / rates[phase] as usize;
        remainder = numerator % rates[phase] as usize;
        let mut input = vec![0.0f32; frames];
        let input_start = input_latency + frame;
        if input_start < source.len() {
            let available = frames.min(source.len() - input_start);
            input[..available].copy_from_slice(&source[input_start..input_start + available]);
        }
        let mut out = vec![0.0f32; count];
        stretch.process(&input, &mut out);
        raw.extend_from_slice(&out);
        expected += count;
        frame = end;
        if frame == splits[phase + 1] && phase < 2 { phase += 1; remainder = 0; }
    }
    let mut tail = vec![0.0f32; output_latency];
    stretch.flush(&mut tail);
    raw.extend_from_slice(&tail);
    let output = raw.get(output_latency..output_latency + expected).ok_or("missing latency tail")?;
    if output.iter().any(|x| !x.is_finite()) { return Err("nonfinite output".into()); }
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut file = io::BufWriter::new(fs::File::create(output_path)?);
    for sample in output { file.write_all(&sample.to_le_bytes())?; }
    file.flush()?;
    let events: Vec<String> = events.into_iter().map(|(source, rate, output)|
        format!("{{\"source_frame\":{source},\"rate\":{},\"output_frame\":{output}}}", rate as f64 / 100.)).collect();
    println!("{{\"input_latency\":{input_latency},\"output_latency\":{output_latency},\"source_frames\":{},\"output_frames\":{},\"elapsed_ms\":{:.3},\"events\":[{}]}}",
        source.len(), output.len(), elapsed_ms, events.join(","));
    Ok(())
}
