#!/usr/bin/env python3
"""Summarize sentence production versus playback time from a trace JSONL file.

This does not estimate audible gap durations: device clock reads and tracing
are not atomic, and a preceding buffer can absorb a production deficit.
"""
import argparse
import json
from pathlib import Path

NAMES = ("trace_synthesis_start", "trace_synthesis_complete", "trace_alignment_start", "trace_alignment_complete")

def analyze(events, speed):
    if speed <= 0:
        raise ValueError("speed percentage must be positive")
    sentences = {}
    run_id = None
    for event in events:
        if event.get("event") not in NAMES:
            continue
        if run_id is None:
            run_id = event.get("run_id")
        if not run_id or event.get("run_id") != run_id:
            raise ValueError("trace must contain exactly one identified run")
        index = event.get("sentence_index")
        if not isinstance(index, int) or index < 0:
            raise ValueError("invalid sentence index")
        group = sentences.setdefault(index, {})
        name = event["event"]
        if name in group:
            raise ValueError(f"duplicate {name} for sentence {index}")
        group[name] = event
    if not sentences:
        raise ValueError("no sentence trace events")
    output = []
    for index, group in sorted(sentences.items()):
        if any(name not in group for name in NAMES):
            raise ValueError(f"incomplete trace for sentence {index}")
        stamps = [group[name].get("monotonic_ns") for name in NAMES]
        if any(not isinstance(t, int) for t in stamps) or stamps != sorted(stamps):
            raise ValueError(f"invalid event times for sentence {index}")
        pcm = group["trace_synthesis_complete"]
        samples, rate = pcm.get("samples"), pcm.get("sample_rate")
        if not isinstance(samples, int) or samples <= 0 or not isinstance(rate, int) or rate <= 0:
            raise ValueError(f"invalid PCM size or rate for sentence {index}")
        audio_ms = samples * 100_000 / (rate * speed)
        synth_ms = (stamps[1] - stamps[0]) / 1_000_000
        align_ms = (stamps[3] - stamps[2]) / 1_000_000
        cycle_ms = (stamps[3] - stamps[0]) / 1_000_000
        output.append({"sentence_index": index, "audio_ms_at_speed": round(audio_ms, 2),
                       "synthesis_ms": round(synth_ms, 2), "alignment_ms": round(align_ms, 2),
                       "production_ms": round(cycle_ms, 2),
                       "production_minus_audio_ms": round(cycle_ms - audio_ms, 2)})
    return {"run_id": run_id, "speed_percent": speed, "sentences": output,
            "note": "Production minus audio is not an audible-gap measurement."}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    parser.add_argument("--speed-percent", type=int, required=True)
    args = parser.parse_args()
    with args.trace.open() as source:
        events = [json.loads(line) for line in source if line.strip()]
    print(json.dumps(analyze(events, args.speed_percent), indent=2))

if __name__ == "__main__":
    main()
