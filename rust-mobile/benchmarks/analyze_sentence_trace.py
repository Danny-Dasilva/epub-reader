#!/usr/bin/env python3
"""Summarize one opt-in Android per-sentence timing trace from raw logcat."""
import argparse
import json
import sys

EVENTS = {"trace_synthesis_start", "trace_synthesis_complete", "trace_alignment_start", "trace_alignment_complete"}


def analyze(lines, run_id):
    sentences = {}
    for line in lines:
        try:
            item = json.loads(line)
        except (ValueError, TypeError):
            continue
        if not isinstance(item, dict) or item.get("run_id") != run_id or item.get("event") not in EVENTS:
            continue
        index = item.get("sentence_index")
        timestamp = item.get("monotonic_ns")
        if type(index) is not int or not 0 <= index < 64 or type(timestamp) is not int or timestamp < 0:
            raise ValueError("invalid sentence index or timestamp")
        events = sentences.setdefault(index, {})
        if item["event"] in events:
            raise ValueError(f"duplicate {item['event']} for sentence {index}")
        events[item["event"]] = item
    if not sentences:
        raise ValueError("no matching sentence trace events")

    rows = []
    for index, events in sorted(sentences.items()):
        start = events.get("trace_synthesis_start")
        complete = events.get("trace_synthesis_complete")
        align_start = events.get("trace_alignment_start")
        aligned = events.get("trace_alignment_complete")
        row = {"sentence_index": index, "complete": False}
        if start is not None:
            row["text_sha256"] = start.get("text_sha256")
            row["text_bytes"] = start.get("text_bytes")
        if start is not None and complete is not None:
            samples, rate = complete.get("samples"), complete.get("sample_rate")
            if type(samples) is not int or samples <= 0 or type(rate) is not int or rate <= 0:
                raise ValueError(f"invalid PCM length for sentence {index}")
            synth_ns = complete["monotonic_ns"] - start["monotonic_ns"]
            if synth_ns < 0:
                raise ValueError(f"synthesis timestamp regression for sentence {index}")
            row.update(pcm_samples=samples, sample_rate=rate, pcm_ms=samples * 1000 / rate,
                       synthesis_ms=synth_ns / 1_000_000)
        if complete is not None and aligned is not None:
            alignment_ns = aligned["monotonic_ns"] - complete["monotonic_ns"]
            if alignment_ns < 0:
                raise ValueError(f"alignment timestamp regression for sentence {index}")
            row.update(alignment_ms=alignment_ns / 1_000_000,
                       alignment_available=aligned.get("available"),
                       word_count=aligned.get("word_count"),
                       valid_ranges=aligned.get("valid_ranges"))
            # Optional in older captures. Preserve the distinction between an
            # available model and an actual successful alignment.
            outcome = aligned.get("outcome")
            if outcome is not None:
                if outcome not in {"unavailable", "ok", "unsupported_transcript", "alignment_error"}:
                    raise ValueError(f"invalid alignment outcome for sentence {index}")
                row["alignment_outcome"] = outcome
            for name in ("spoken_word_count", "pcm_frames"):
                if name in aligned:
                    value = aligned[name]
                    if type(value) is not int or value < 0:
                        raise ValueError(f"invalid {name} for sentence {index}")
                    row[name] = value
        if align_start is not None and complete is not None:
            wait_ns = align_start["monotonic_ns"] - complete["monotonic_ns"]
            if wait_ns < 0:
                raise ValueError(f"alignment started before synthesis completed for sentence {index}")
            row["post_synthesis_to_alignment_ms"] = wait_ns / 1_000_000
        if align_start is not None and aligned is not None:
            work_ns = aligned["monotonic_ns"] - align_start["monotonic_ns"]
            if work_ns < 0:
                raise ValueError(f"alignment timestamp regression for sentence {index}")
            row["alignment_work_ms"] = work_ns / 1_000_000
        if start is not None and complete is not None and aligned is not None:
            row["complete"] = True
            row["synthesis_and_alignment_ms"] = (aligned["monotonic_ns"] - start["monotonic_ns"]) / 1_000_000
        rows.append(row)
    for row in rows:
        index = row["sentence_index"]
        current, following = sentences[index], sentences.get(index + 1, {})
        align_start = current.get("trace_alignment_start")
        aligned = current.get("trace_alignment_complete")
        next_start = following.get("trace_synthesis_start")
        next_end = following.get("trace_synthesis_complete")
        if all((align_start, aligned, next_start, next_end)):
            overlap = max(0, min(aligned["monotonic_ns"], next_end["monotonic_ns"])
                          - max(align_start["monotonic_ns"], next_start["monotonic_ns"]))
            row["next_synthesis_overlap_ms"] = overlap / 1_000_000
    return {"run_id": run_id, "sentences": rows,
            "limitations": ["producer event times are not speaker output or gap measurements",
                            "post_synthesis_to_alignment_ms includes text normalization, handoff, waiting and instrumentation; alignment_work_ms includes instrumentation overhead",
                            "alignment validity is structural, not acoustic",
                            "traces are capped at 64 sentences and can be incomplete"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run_id")
    parser.add_argument("log", help="logcat captured with -v raw -s NarratorBench:I '*:S'")
    args = parser.parse_args()
    try:
        with open(args.log, encoding="utf-8") as source:
            result = analyze(source, args.run_id)
    except (OSError, ValueError) as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
