#!/usr/bin/env python3
"""Approximate spectral alignment of unmodified speech, not ground truth."""
import hashlib
import json
import sys
import wave

import numpy as np
import probe

RATE = probe.sample_rate
WINDOW = 600  # 25 ms
HOP = 240     # 10 ms
FFT = 1024

def features(audio):
    if len(audio) < WINDOW: raise ValueError('audio is too short')
    frames = np.lib.stride_tricks.sliding_window_view(audio, WINDOW)[::HOP]
    spectrum = np.abs(np.fft.rfft(frames * np.hanning(WINDOW), n=FFT, axis=1))
    # Aggregate adjacent bins rather than depending on exact waveform phase.
    spectrum = spectrum[:, 2:322].reshape(len(frames), 80, 4).mean(axis=2)
    log_spectrum = np.log(spectrum + 1e-5)
    log_spectrum -= log_spectrum.mean(axis=1, keepdims=True)
    norm = np.linalg.norm(log_spectrum, axis=1, keepdims=True)
    log_spectrum /= np.maximum(norm, 1e-9)
    energy = np.clip(np.log10(np.sqrt(np.mean(frames ** 2, axis=1)) + 1e-6), -5, 0) / 5
    return np.column_stack((log_spectrum, energy * 0.25))

def align(original, stretched, rate, band_seconds=0.35, expected_mapping=None):
    a, b = features(original), features(stretched)
    rows, cols = len(a), len(b)
    cost = np.full((rows, cols), np.inf, dtype=np.float64)
    steps = np.zeros((rows, cols), dtype=np.uint8)
    band = int(band_seconds * RATE / HOP)
    for i in range(rows):
        expected = i / rate if expected_mapping is None else expected_mapping(i)
        lo = max(0, int(expected) - band)
        hi = min(cols, int(expected) + band + 1)
        distances = np.sum((b[lo:hi] - a[i]) ** 2, axis=1)
        for j in range(lo, hi):
            local = distances[j - lo]
            if i == 0 and j == 0:
                cost[i, j] = local
                continue
            choices = (cost[i - 1, j - 1] if i and j else np.inf,
                       cost[i - 1, j] + 0.03 if i else np.inf,
                       cost[i, j - 1] + 0.03 if j else np.inf)
            choice = int(np.argmin(choices))
            cost[i, j] = local + choices[choice]
            steps[i, j] = choice
    if not np.isfinite(cost[-1, -1]): raise ValueError('no alignment within band')
    mapping = [[] for _ in range(rows)]
    i, j = rows - 1, cols - 1
    while True:
        mapping[i].append(j)
        if i == 0 and j == 0: break
        step = steps[i, j]
        if step == 0: i -= 1; j -= 1
        elif step == 1: i -= 1
        else: j -= 1
    return np.array([np.median(row) for row in mapping]), float(cost[-1, -1])

def main(wav_path, timing_path):
    with wave.open(wav_path, 'rb') as wav:
        if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate()) != (1, 2, RATE):
            raise ValueError('expected 24 kHz mono 16-bit WAV')
        source = np.frombuffer(wav.readframes(wav.getnframes()), dtype='<i2').astype(np.float32) / 32768.
    metadata = json.load(open(timing_path))
    words = metadata['runs'][0]['words']
    if not words: raise ValueError('no model word timing')
    results = []
    for rate in [0.5, 1.0, 1.25, 1.5, 2.0]:
        output, _, _ = probe.stretch(source, rate)
        mapping, cost = align(source, output, rate)
        source_centers = np.arange(len(mapping)) * HOP + WINDOW / 2
        deviations_ms = (mapping * HOP + WINDOW / 2 - source_centers / rate) * 1000 / RATE
        frames = np.lib.stride_tricks.sliding_window_view(source, WINDOW)[::HOP]
        spoken = np.sqrt(np.mean(frames ** 2, axis=1)) > 0.01
        marks = []
        for word in words:
            source_frame = max(0, min(len(mapping) - 1, round((word['samples'][0] - WINDOW / 2) / HOP)))
            actual_ms = (mapping[source_frame] * HOP + WINDOW / 2) * 1000 / RATE
            expected_ms = word['samples'][0] * 1000 / RATE / rate
            marks.append({'word': word['text'], 'estimated_deviation_ms': round(actual_ms - expected_ms, 1)})
        results.append({'rate': rate, 'path_cost': round(cost, 2),
                        'max_abs_path_deviation_ms': round(float(np.max(np.abs(deviations_ms))), 1),
                        'max_abs_active_audio_deviation_ms': round(float(np.max(np.abs(deviations_ms[spoken]))), 1) if np.any(spoken) else None,
                        'max_abs_estimated_deviation_ms': max(abs(mark['estimated_deviation_ms']) for mark in marks),
                        'marks': marks})
    print(json.dumps({'source_sha256': hashlib.sha256(open(wav_path, 'rb').read()).hexdigest(),
                      'text': metadata['input_text'], 'frame_ms': 25, 'hop_ms': 10, 'band_ms': 350,
                      'limitation': 'Band-constrained spectral alignment of one model-timed sentence, not human word-boundary ground truth.',
                      'results': results}, indent=2))

if __name__ == '__main__':
    main(*sys.argv[1:3])
