#!/usr/bin/env python3
"""Compare separate instrumented runs of the fixed Sky timing fixture."""
import argparse
import json
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("baseline", type=Path)
parser.add_argument("candidate", type=Path)
args = parser.parse_args()

def read(path):
    events = []
    for line in path.read_text().splitlines():
        start = line.find("{")
        if start >= 0:
            try: events.append(json.loads(line[start:]))
            except json.JSONDecodeError: pass
    return events

baseline, candidate = read(args.baseline), read(args.candidate)
def event(events, kind, index):
    matches = [item for item in events if item.get("event") == kind and item.get("sentence_index") == index]
    if len(matches) != 1: raise ValueError(f"expected one {kind} for sentence {index}")
    return matches[0]

baseline_segments = [x for x in baseline if x.get("event") == "trace_output_segment"]
candidate_segments = [x for x in candidate if x.get("event") == "trace_output_segment"]
if [(x["sentence"], x["boundary_frame"], x["segment_frames"]) for x in baseline_segments] != [
        (x["sentence"], x["boundary_frame"], x["segment_frames"]) for x in candidate_segments]:
    raise ValueError("output segment frame counts differ")

rows = []
for index in range(3):
    start = event(baseline, "trace_sky_synthesis_start", index)["monotonic_ns"]
    end = event(baseline, "trace_sky_alignment_end", index)["monotonic_ns"]
    probe = event(candidate, "trace_sky_model_timing_probe", index)
    fallback_ms = None
    if not probe["accepted"]:
        fallback_start = event(candidate, "trace_sky_synthesis_start", index)["monotonic_ns"]
        fallback_end = event(candidate, "trace_sky_alignment_end", index)["monotonic_ns"]
        fallback_ms = (fallback_end - fallback_start) / 1_000_000
    rows.append({"sentence": index, "baseline_synthesis_and_alignment_ms": (end-start)/1_000_000,
                 "candidate_preflight_and_optional_model_ms": probe["elapsed_ms"],
                 "candidate_fallback_synthesis_and_alignment_ms": fallback_ms,
                 "candidate_model_accepted": probe["accepted"]})

def observations(events, segments):
    boundaries = {x["sentence"]: x["boundary_frame"] for x in segments}
    result = {}
    for item in events:
        if item.get("event") != "ui_highlight_observation" or item.get("source_start") is None: continue
        key = (item["sentence"], item["source_start"], item["source_end"])
        if key not in result:
            boundary = boundaries[item["sentence"]]
            result[key] = ((item["word_start_frame"]-boundary)/24, (item["word_end_frame"]-boundary)/24, item["timing_source"])
    return result

a, b = observations(baseline, baseline_segments), observations(candidate, candidate_segments)
if set(a) != set(b): raise ValueError("observed source ranges differ")
words = [{"sentence": key[0], "source": list(key[1:]),
          "start_difference_ms": round(b[key][0]-a[key][0], 3),
          "end_difference_ms": round(b[key][1]-a[key][1], 3),
          "baseline_source": a[key][2], "candidate_source": b[key][2]} for key in sorted(a)]
def underruns(events):
    return next(x["underruns"] for x in events if x.get("event") == "trace_output_end")
report = {"sentences": rows, "words": words, "baseline_underruns": underruns(baseline),
          "candidate_underruns": underruns(candidate),
          "limitation": "One separate emulator run per mode; not a phone benchmark, acoustic annotation, or proof of audible continuity."}
print(json.dumps(report, indent=2))
