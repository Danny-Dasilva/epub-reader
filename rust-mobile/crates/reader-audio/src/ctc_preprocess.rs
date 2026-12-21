//! Shared, bounded preprocessing for the 16 kHz CTC acoustic model.
use std::sync::OnceLock;

/// Prepare mono 24 kHz PCM for the 16 kHz model. This produces model input,
/// not playback audio or evidence that aligned word boundaries are accurate.
pub fn preprocess_24khz(pcm: &[f32]) -> Result<Vec<f32>, &'static str> {
    if pcm.len() < 600 || pcm.len() > 24_000 * 20 || pcm.iter().any(|s| !s.is_finite()) {
        return Err("expected finite 24 kHz PCM of 25 ms to 20 seconds");
    }
    let mut samples = downsample_24_to_16(pcm);
    let mean = samples.iter().sum::<f32>() / samples.len() as f32;
    // Finite input alone is insufficient: unusually large samples can
    // overflow the resampler or the f32 accumulation before normalization.
    if !mean.is_finite() { return Err("non-finite audio normalization"); }
    let variance = samples.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / samples.len() as f32;
    if !variance.is_finite() { return Err("non-finite audio normalization"); }
    if variance < 1e-12 { return Err("audio is silent"); }
    let scale = (variance + 1e-7).sqrt();
    for sample in &mut samples {
        let normalized = (*sample - mean) / scale;
        if !normalized.is_finite() { return Err("non-finite audio normalization"); }
        *sample = normalized;
    }
    Ok(samples)
}

/// Centered windowed-sinc conversion; callers validate duration and finiteness.
pub fn downsample_24_to_16(input: &[f32]) -> Vec<f32> {
    let count = input.len() * 2 / 3;
    static COEFFICIENTS: OnceLock<[[f64; 49]; 2]> = OnceLock::new();
    let coefficients = COEFFICIENTS.get_or_init(|| {
        let mut phases = [[0.; 49]; 2];
        for (phase, taps) in phases.iter_mut().enumerate() {
            for (index, tap) in taps.iter_mut().enumerate() {
                let x = phase as f64 * 0.5 - (index as isize - 24) as f64;
                if x.abs() > 24. { continue; }
                let cutoff = 0.30_f64;
                let sinc = if x.abs() < 1e-12 { 2. * cutoff } else {
                    (2. * std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
                };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * x / 24.).cos();
                *tap = sinc * window;
            }
        }
        phases
    });
    (0..count).map(|n| {
        let center = n * 3 / 2;
        let phase = n % 2;
        let mut value = 0.;
        let mut weight = 0.;
        let first = center.saturating_sub(24);
        let end = (center + 25).min(input.len());
        for (i, sample) in input.iter().enumerate().take(end).skip(first) {
            let w = coefficients[phase][i + 24 - center];
            value += *sample as f64 * w;
            weight += w;
        }
        (value / weight.max(1e-12)) as f32
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::preprocess_24khz;

    #[test]
    fn rejects_overflow_from_finite_pcm_before_model_input() {
        // The sum overflows even though each original sample is finite.
        let constant = vec![f32::MAX / 4.; 2400];
        assert!(constant.iter().all(|sample| sample.is_finite()));
        assert_eq!(preprocess_24khz(&constant), Err("non-finite audio normalization"));

        // Alternating large values can have a finite mean while squaring
        // differences overflows the f32 variance accumulation.
        let alternating: Vec<f32> = (0..2400).map(|i| if i % 2 == 0 { 1e20 } else { -1e20 }).collect();
        assert!(alternating.iter().all(|sample| sample.is_finite()));
        assert_eq!(preprocess_24khz(&alternating), Err("non-finite audio normalization"));
    }

    #[test]
    fn normal_pcm_produces_finite_normalized_samples() {
        let pcm: Vec<_> = (0..2400).map(|i| ((i as f32) * 0.07).sin() * 0.5).collect();
        let output = preprocess_24khz(&pcm).unwrap();
        assert_eq!(output.len(), 1600);
        assert!(output.iter().all(|sample| sample.is_finite()));
    }
}
