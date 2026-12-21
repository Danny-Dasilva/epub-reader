//! Sky v3's deterministic decoder noise and edge fade.

pub fn gaussian_noise(length: usize, seed: u32) -> Vec<f32> {
    let mut state = if seed == 0 { 0x6d2b79f5u32 } else { seed };
    let mut random = || {
        state = state.wrapping_add(0x6d2b79f5);
        let mut value = (state ^ (state >> 15)).wrapping_mul(1 | state);
        value = value.wrapping_add((value ^ (value >> 7)).wrapping_mul(61 | value)) ^ value;
        ((value ^ (value >> 14)) as f64) / 4_294_967_296.0
    };
    let mut output = Vec::with_capacity(length);
    while output.len() < length {
        let first = random().max(f64::EPSILON);
        let second = random();
        let magnitude = (-2. * first.ln()).sqrt();
        let phase = std::f64::consts::TAU * second;
        output.push((magnitude * phase.cos()) as f32);
        if output.len() < length { output.push((magnitude * phase.sin()) as f32); }
    }
    output
}

pub fn edge_fade(pcm: &mut [f32], rate: u32) {
    let frames = ((rate as u64 * 5 + 500) / 1000) as usize;
    let frames = frames.min(pcm.len() / 2);
    for i in 0..frames {
        let gain = if frames == 1 { 1. } else { i as f32 / (frames - 1) as f32 };
        let end = pcm.len() - i - 1;
        pcm[i] *= gain;
        pcm[end] *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_noise_matches_web_fixture() {
        let expected = [0.66931206, 3.9479613, -1.9198269, 0.3997435];
        for (actual, expected) in gaussian_noise(4, 0).iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-6);
        }
        assert_eq!(gaussian_noise(3, 7), gaussian_noise(3, 7));
        assert!(gaussian_noise(0, 7).is_empty());
    }
    #[test]
    fn fade_is_symmetric_and_handles_short_buffers() {
        let mut pcm = vec![1.; 6];
        edge_fade(&mut pcm, 1000);
        assert_eq!(pcm, [0., 0.5, 1., 1., 0.5, 0.]);
        edge_fade(&mut [], 24000);
    }
}
