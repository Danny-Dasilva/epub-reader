#!/usr/bin/env python3
"""Validate events for the fixed Sky model-timing/fallback EPUB fixture."""
import argparse
import json
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("log", type=Path)
parser.add_argument("--require-preflight", action="store_true")
args = parser.parse_args()
events = []
for line in args.log.read_text().splitlines():
    start = line.find("{")
    if start >= 0:
        try: events.append(json.loads(line[start:]))
        except json.JSONDecodeError: pass
probes = {event["sentence"]: event for event in events if event.get("event") == "trace_sky_model_timing_probe"}
if set(probes) != {0, 1, 2} or [probes[i]["accepted"] for i in range(3)] != [True, True, False]:
    raise SystemExit(f"unexpected model-timing decisions: {probes}")
if args.require_preflight and [probes[i].get("preflight") for i in range(3)] != [True, True, False]:
    raise SystemExit("unexpected preflight decisions")
if not any(event.get("event") == "trace_sky_alignment_end" and event.get("sentence_index") == 2
           and event.get("aligned") is True for event in events):
    raise SystemExit("number did not receive CTC alignment")
segments = [event for event in events if event.get("event") == "trace_output_segment"]
if len(segments) != 3 or [s["sentence"] for s in segments] != [0, 1, 2]:
    raise SystemExit("missing or out-of-order output segments")
if segments[0]["boundary_frame"] != 0 or any(a["boundary_frame"] + a["segment_frames"] != b["boundary_frame"]
                                               for a, b in zip(segments, segments[1:])):
    raise SystemExit("output segment frame ranges are not adjacent")
expected = {(0, 0, 0, 7, "model"), (0, 0, 8, 9, "model"),
            (0, 1, 11, 14, "model"), (0, 1, 15, 19, "model"),
            (0, 1, 20, 22, "model"), (0, 1, 23, 27, "model"),
            (0, 2, 29, 32, "alignment"), (0, 2, 33, 40, "alignment"),
            (0, 2, 41, 44, "alignment"), (0, 2, 45, 50, "alignment")}
observed = {(event.get("chapter"), event.get("sentence"), event.get("source_start"),
             event.get("source_end"), event.get("timing_source"))
            for event in events if event.get("event") == "ui_highlight_observation"
            and event.get("source_start") is not None}
if observed != expected:
    raise SystemExit(f"highlight ranges differ; missing={sorted(expected-observed)}, extra={sorted(observed-expected)}")
end = next((event for event in events if event.get("event") == "trace_output_end"), None)
if not end or end.get("output_failed") or end.get("producer_error"):
    raise SystemExit("output did not complete successfully")
print(json.dumps({"model_decisions": [probes[i] for i in range(3)], "word_ranges": len(observed),
                  "segments": len(segments), "underruns_before_drain": end.get("underruns"),
                  "limitation": "UI samples are pre-paint; frame adjacency does not prove audible continuity or acoustic word accuracy."}, indent=2))
