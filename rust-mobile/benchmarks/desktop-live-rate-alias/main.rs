//! Demonstrate that the experimental linear converter needs antialiasing.
#[path = "../../apps/desktop/src/live_rate.rs"]
mod live_rate;
use live_rate::{LiveRate, Source};
use std::collections::VecDeque;
struct Queue(VecDeque<f32>);
impl Source for Queue {
    fn available(&self) -> usize { self.0.len() }
    fn peek(&self, index: usize) -> f32 { self.0[index] }
    fn consume(&mut self, count: usize) { self.0.drain(..count); }
}
fn main() {
    let rate = 24_000.;
    let mut source = Queue((0..24_000).map(|n| (2. * std::f32::consts::PI * 9000. * n as f32 / rate).sin()).collect());
    let mut output = vec![0.; 24_000];
    let result = LiveRate::default().render(&mut source, &mut output, 200, true).unwrap();
    let output = &output[..result.output_frames];
    let mut sum = 0f64;
    let mut correlation = 0f64;
    let mut reference_power = 0f64;
    for (n, &sample) in output.iter().enumerate() {
        let reference = -(2. * std::f64::consts::PI * 6000. * n as f64 / rate as f64).sin();
        sum += (sample as f64).powi(2);
        correlation += sample as f64 * reference;
        reference_power += reference * reference;
    }
    let rms = (sum / output.len() as f64).sqrt();
    let corr = correlation / (sum * reference_power).sqrt();
    assert_eq!(output.len(), 12_000);
    assert!(rms > 0.70 && corr > 0.99, "expected a strong alias: rms={rms}, correlation={corr}");
    println!("9 kHz at 24 kHz, 2x: {} frames; output RMS {:.4}, correlation with aliased 6 kHz {:.6}", output.len(), rms, corr);
}
