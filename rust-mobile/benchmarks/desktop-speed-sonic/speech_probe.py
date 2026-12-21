#!/usr/bin/env python3
"""Measure injected markers, not human-verified speech/word boundaries."""
import hashlib
import json
import sys
import wave

import numpy as np
import probe

wav_path, timing_path = sys.argv[1:3]
with wave.open(wav_path, 'rb') as wav:
    if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, probe.sample_rate):
        raise ValueError('expected 24 kHz, mono, 16-bit WAV')
    source = np.frombuffer(wav.readframes(wav.getnframes()), dtype='<i2').astype(np.float32) / 32768.
metadata = json.load(open(timing_path))
words = metadata['runs'][0]['words']
if not words or len(words) > 16: raise ValueError('expected 1–16 model word ranges')
marker_length = round(0.025 * probe.sample_rate)
marked = source * 0.55
markers = []
for index, word in enumerate(words):
    start = word['samples'][0]
    frequency = 3600 + 400 * index
    if start + marker_length > len(marked) or frequency >= probe.sample_rate / 2:
        raise ValueError('marker outside signal or Nyquist range')
    time = np.arange(marker_length) / probe.sample_rate
    marked[start:start + marker_length] += (0.35 * np.hanning(marker_length) * np.sin(2 * np.pi * frequency * time)).astype(np.float32)
    markers.append((word['text'], start, frequency))

def measure(signal, frequency, expected):
    window = round(0.020 * probe.sample_rate)
    hop = round(0.0025 * probe.sample_rate)
    basis = np.exp(-2j * np.pi * frequency * np.arange(window) / probe.sample_rate) * np.hanning(window)
    lo = max(0, int(expected - 0.12 * probe.sample_rate) - window // 2)
    hi = min(len(signal) - window, int(expected + 0.12 * probe.sample_rate) - window // 2)
    if lo > hi: return None
    samples = [(abs(np.dot(basis, signal[start:start + window])), start + window // 2)
               for start in range(lo, hi + 1, hop)]
    return max(samples)[1]

results = []
for rate in [0.5, 1.0, 1.25, 1.5, 2.0]:
    output, first, elapsed = probe.stretch(marked, rate)
    values = []
    for text, start, frequency in markers:
        source_center = start + marker_length / 2
        expected = source_center / rate
        observed = measure(output, frequency, expected)
        values.append({'word': text, 'error_ms': None if observed is None else round((observed - expected) * 1000 / probe.sample_rate, 1)})
    errors = [abs(value['error_ms']) for value in values if value['error_ms'] is not None]
    results.append({'rate': rate, 'output_seconds': round(len(output) / probe.sample_rate, 3),
                    'first_output_after_input_ms': round(first * 1000 / probe.sample_rate),
                    'processing_ms': round(elapsed, 2), 'max_abs_marker_error_ms': max(errors), 'markers': values})
print(json.dumps({'library': probe.library, 'sample_rate': probe.sample_rate,
                  'source_sha256': hashlib.sha256(open(wav_path, 'rb').read()).hexdigest(),
                  'text': metadata['input_text'], 'limitation': 'Synthetic tones injected at model-derived word starts; not human annotation or unmodified speech.',
                  'results': results}, indent=2))
