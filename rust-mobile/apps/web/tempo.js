// Waveform-similarity overlap-add for mono speech. The output length is
// deterministic so the audio queue can retain its source-time clock.
export function stretchTempo(input, sampleRate, rate) {
  if (rate === 1 || input.length === 0) return input;
  const length = Math.max(1, Math.round(input.length / rate));
  if (input.length === 1) return new Float32Array(length).fill(input[0]);
  const output = new Float32Array(length);
  const window = Math.min(Math.round(sampleRate * 0.040), input.length, Math.max(2, Math.floor(length / 2)));
  const hop = Math.max(1, Math.round(window * 0.6));
  const radius = Math.round(sampleRate * 0.008);
  const sourceEnd = input.length - window;
  const targetEnd = length - window;
  if (targetEnd < 0) return input.slice(0, length);
  output.set(input.subarray(0, window));
  let previous = 0;
  let previousSource = 0;
  for (let position = Math.min(hop, targetEnd); previous < targetEnd; position = Math.min(position + hop, targetEnd)) {
    const overlap = previous + window - position;
    const centre = Math.min(sourceEnd, Math.max(previousSource, Math.round(position * rate)));
    const source = position === targetEnd ? sourceEnd : bestMatch(input, output, position, overlap, centre, previousSource, sourceEnd, radius);
    for (let index = 0; index < overlap; index++) {
      const mix = (index + 1) / (overlap + 1);
      output[position + index] += (input[source + index] - output[position + index]) * mix;
    }
    output.set(input.subarray(source + overlap, source + window), position + overlap);
    previous = position;
    previousSource = source;
  }
  return output;
}

function bestMatch(input, output, position, overlap, centre, previous, end, radius) {
  const start = Math.max(previous, centre - radius);
  const stop = Math.min(end, centre + radius);
  let energy = 0;
  for (let row = 0; row < overlap; row += 4) energy += output[position + row] ** 2;
  if (energy < 1e-8) return centre;

  let best = centre, score = -Infinity;
  const consider = source => {
    let dot = 0, candidateEnergy = 0;
    for (let row = 0; row < overlap; row += 4) {
      const value = input[source + row];
      dot += value * output[position + row];
      candidateEnergy += value * value;
    }
    if (candidateEnergy < 1e-8) return;
    const similarity = dot / Math.sqrt(energy * candidateEnergy);
    if (similarity > score + 1e-7 || (Math.abs(similarity - score) <= 1e-7 && Math.abs(source - centre) < Math.abs(best - centre))) {
      best = source;
      score = similarity;
    }
  };
  consider(centre);
  for (let source = start; source <= stop; source += 6) consider(source);
  const coarse = best;
  for (let source = Math.max(start, coarse - 5); source <= Math.min(stop, coarse + 5); source++) consider(source);
  return best;
}
