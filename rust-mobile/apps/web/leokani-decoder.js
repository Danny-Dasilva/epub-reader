// Exploratory Leokani spectrum-to-PCM decoder. This accepts model spectra,
// not text, and does not provide source-word timings.
const FFT = 1024;
const HOP = 300;
const PAD = (FFT - HOP) / 2;
// The transform geometry never changes. Computing sine/cosine inside each
// butterfly repeats the same 1,023 pairs for every frame of every sentence.
const TWIDDLES = Array.from({ length: 10 }, (_, stage) => {
  const size = 2 ** (stage + 1);
  const values = new Float64Array(size);
  for (let j = 0; j < size / 2; j++) {
    const angle = 2 * Math.PI * j / size;
    values[2 * j] = Math.cos(angle);
    values[2 * j + 1] = Math.sin(angle);
  }
  return values;
});
const WINDOW = Float64Array.from({ length: FFT }, (_, i) => 0.5 - 0.5 * Math.cos(2 * Math.PI * i / FFT));

function inverseFft(real, imag) {
  for (let i = 1, j = 0; i < FFT; i++) {
    let bit = FFT >> 1;
    while (j & bit) { j ^= bit; bit >>= 1; }
    j ^= bit;
    if (i < j) {
      [real[i], real[j]] = [real[j], real[i]];
      [imag[i], imag[j]] = [imag[j], imag[i]];
    }
  }
  for (let size = 2, stage = 0; size <= FFT; size *= 2, stage++) {
    const twiddles = TWIDDLES[stage];
    for (let start = 0; start < FFT; start += size) {
      for (let j = 0; j < size / 2; j++) {
        const cos = twiddles[2 * j], sin = twiddles[2 * j + 1];
        const a = start + j, b = a + size / 2;
        const re = real[b] * cos - imag[b] * sin;
        const im = real[b] * sin + imag[b] * cos;
        real[b] = real[a] - re; imag[b] = imag[a] - im;
        real[a] += re; imag[a] += im;
      }
    }
  }
}

export function decodeSpectrum(magnitude, phase, frames) {
  if (!Number.isSafeInteger(frames) || frames < 1 || frames > 16000 ||
      magnitude.length !== 513 * frames || phase.length !== magnitude.length) {
    throw new Error('invalid spectrum dimensions');
  }
  const size = (frames - 1) * HOP + FFT;
  const audio = new Float64Array(size), envelope = new Float64Array(size);
  const real = new Float64Array(FFT), imag = new Float64Array(FFT);
  for (let frame = 0; frame < frames; frame++) {
    for (let bin = 0; bin <= FFT / 2; bin++) {
      const index = bin * frames + frame, mag = magnitude[index], angle = phase[index];
      if (!Number.isFinite(mag) || !Number.isFinite(angle)) throw new Error('non-finite spectrum');
      real[bin] = mag * Math.cos(angle); imag[bin] = mag * Math.sin(angle);
    }
    for (let bin = 1; bin < FFT / 2; bin++) { real[FFT - bin] = real[bin]; imag[FFT - bin] = -imag[bin]; }
    inverseFft(real, imag);
    for (let i = 0; i < FFT; i++) {
      const at = frame * HOP + i, w = WINDOW[i];
      audio[at] += real[i] / FFT * w; envelope[at] += w * w;
    }
  }
  return Float32Array.from(audio.subarray(PAD, size - PAD), (value, i) => {
    const sample = value / Math.max(envelope[PAD + i], 1e-11);
    if (!Number.isFinite(sample)) throw new Error('non-finite PCM');
    return sample;
  });
}
