#!/usr/bin/env python3
"""Synthetic streaming probe; no app integration or audible-quality claim."""
import ctypes
import ctypes.util
import json
import platform
import time

import numpy as np

library = ctypes.util.find_library('sonic')
if not library:
    raise SystemExit('libsonic is not installed')
sonic = ctypes.CDLL(library)
ptr = ctypes.c_void_p
fp = ctypes.POINTER(ctypes.c_float)
sonic.sonicCreateStream.argtypes = [ctypes.c_int, ctypes.c_int]
sonic.sonicCreateStream.restype = ptr
sonic.sonicDestroyStream.argtypes = [ptr]
sonic.sonicSetSpeed.argtypes = [ptr, ctypes.c_float]
sonic.sonicSetPitch.argtypes = [ptr, ctypes.c_float]
sonic.sonicWriteFloatToStream.argtypes = [ptr, fp, ctypes.c_int]
sonic.sonicWriteFloatToStream.restype = ctypes.c_int
sonic.sonicReadFloatFromStream.argtypes = [ptr, fp, ctypes.c_int]
sonic.sonicReadFloatFromStream.restype = ctypes.c_int
sonic.sonicSamplesAvailable.argtypes = [ptr]
sonic.sonicSamplesAvailable.restype = ctypes.c_int
sonic.sonicFlushStream.argtypes = [ptr]
sonic.sonicFlushStream.restype = ctypes.c_int

sample_rate = 24000
frequencies = [180, 270, 360, 450, 540, 630]
lengths = [0.27, 0.68, 0.21, 1.05, 0.42, 0.32]
parts, starts = [], []
offset = 0
for frequency, seconds in zip(frequencies, lengths):
    count = round(seconds * sample_rate)
    starts.append(offset)
    t = np.arange(count) / sample_rate
    envelope = np.minimum(1., np.minimum(np.arange(count), np.arange(count)[::-1]) / 120.)
    parts.append((0.35 * envelope * np.sin(2 * np.pi * frequency * t)).astype(np.float32))
    gap = np.zeros(round(0.08 * sample_rate), dtype=np.float32)
    parts.append(gap)
    offset += count + len(gap)
source = np.concatenate(parts)

def stretch(source, rate):
    stream = sonic.sonicCreateStream(sample_rate, 1)
    if not stream: raise RuntimeError('sonicCreateStream failed')
    sonic.sonicSetSpeed(stream, rate)
    sonic.sonicSetPitch(stream, 1.0)
    pieces, first_output_input = [], None
    started = time.perf_counter()
    def drain():
        nonlocal first_output_input
        available = sonic.sonicSamplesAvailable(stream)
        if available <= 0: return
        out = np.empty(available, dtype=np.float32)
        got = sonic.sonicReadFloatFromStream(stream, out.ctypes.data_as(fp), available)
        if got < 0 or got > available: raise RuntimeError('invalid Sonic read')
        pieces.append(out[:got])
        if first_output_input is None: first_output_input = fed
    try:
        fed = 0
        for offset in range(0, len(source), 480):
            chunk = np.ascontiguousarray(source[offset:offset + 480])
            if not sonic.sonicWriteFloatToStream(stream, chunk.ctypes.data_as(fp), len(chunk)):
                raise RuntimeError('Sonic write failed')
            fed += len(chunk)
            drain()
        if not sonic.sonicFlushStream(stream): raise RuntimeError('Sonic flush failed')
        drain()
    finally:
        sonic.sonicDestroyStream(stream)
    output = np.concatenate(pieces)
    processing_ms = (time.perf_counter() - started) * 1000
    return output, first_output_input, processing_ms

def run(rate):
    output, first_output_input, processing_ms = stretch(source, rate)
    # Classify 10 ms windows by correlation with each distinct input tone.
    window = 240
    n = np.arange(window) / sample_rate
    basis = np.array([np.exp(-2j * np.pi * frequency * n) for frequency in frequencies])
    labels = []
    for offset in range(0, len(output) - window + 1, window):
        powers = np.abs(basis @ output[offset:offset + window])
        winner = int(np.argmax(powers))
        labels.append(winner if powers[winner] > 8 else -1)
    observed = []
    for index in range(len(frequencies)):
        candidates = [i for i, label in enumerate(labels) if label == index]
        observed.append(None if not candidates else candidates[0] * window)
    errors = [None if actual is None else round((actual - start / rate) * 1000 / sample_rate, 2)
              for start, actual in zip(starts, observed)]
    return {'rate': rate, 'source_seconds': round(len(source) / sample_rate, 3),
            'output_seconds': round(len(output) / sample_rate, 3),
            'first_output_after_input_ms': None if first_output_input is None else round(first_output_input * 1000 / sample_rate),
            'onset_error_ms_vs_uniform_scaling': errors,
            'processing_ms': round(processing_ms, 2)}

if __name__ == '__main__':
    print(json.dumps({'library': library, 'platform': platform.platform(), 'sample_rate': sample_rate,
                      'input': 'six distinct synthetic tones with short gaps; 20 ms streaming writes',
                      'results': [run(rate) for rate in [0.5, 1.0, 1.25, 1.5, 2.0]]}, indent=2))
