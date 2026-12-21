#!/usr/bin/env python3
"""Validate sampled reader state against separately supplied source ranges.

This checks neither painted pixels nor acoustic word boundaries. The input is
a JSON list of decoded benchmark events from one or more runs. The expectations
file is independently prepared from the exact fixture's parsed chapter text.
"""
import argparse
import json
import re
from pathlib import Path


def uint(value, name, positive=False):
    if type(value) is not int or value < (1 if positive else 0):
        raise ValueError(f"invalid {name}")
    return value


def validate(events, expected, run_id, require_all=False, frame_semantics="presented-count"):
    if not isinstance(events, list) or not isinstance(expected, dict):
        raise ValueError("events must be a list and expectations an object")
    if not isinstance(run_id, str) or not run_id:
        raise ValueError("missing run ID")
    if frame_semantics not in ("presented-count", "legacy-next-frame"):
        raise ValueError("invalid frame semantics")
    fixture = expected.get("fixture_sha256")
    if not isinstance(fixture, str) or not re.fullmatch(r"[0-9a-f]{64}", fixture):
        raise ValueError("invalid expected fixture hash")
    entries = expected.get("sentences")
    if not isinstance(entries, list) or not entries:
        raise ValueError("expected sentences must be nonempty")
    allowed = {}
    sentence_bounds = {}
    for entry in entries:
        if not isinstance(entry, dict):
            raise ValueError("invalid expected sentence")
        key = (uint(entry.get("chapter"), "expected chapter"),
               uint(entry.get("sentence"), "expected sentence"))
        ranges = entry.get("source_ranges")
        if key in allowed or not isinstance(ranges, list) or not ranges:
            raise ValueError("duplicate sentence or empty source ranges")
        previous = 0
        checked = set()
        for pair in ranges:
            if not isinstance(pair, list) or len(pair) != 2:
                raise ValueError("invalid expected source range")
            start, end = (uint(pair[0], "expected start"), uint(pair[1], "expected end"))
            if start < previous or start >= end:
                raise ValueError("expected source ranges overlap or are empty")
            checked.add((start, end))
            previous = end
        allowed[key] = checked
        bounds = entry.get("sentence_bounds")
        if bounds is not None:
            if (not isinstance(bounds, list) or len(bounds) != 2
                    or any(type(value) is not int or value < 0 for value in bounds)
                    or bounds[0] >= bounds[1]
                    or any(start < bounds[0] or end > bounds[1] for start, end in checked)):
                raise ValueError("invalid expected sentence bounds")
            sentence_bounds[key] = tuple(bounds)

    relevant = []
    for event in events:
        if not isinstance(event, dict):
            raise ValueError("event must be an object")
        if event.get("run_id") == run_id and event.get("event") in (
                "reader_ready", "ui_highlight_session", "ui_highlight_observation"):
            relevant.append(event)
    ready = [event for event in relevant if event.get("event") == "reader_ready"]
    if len(ready) != 1 or ready[0].get("fixture_sha256") != fixture:
        raise ValueError("fixture identity missing or mismatched")
    current, sessions, ended, last_ns, ready_seen = None, set(), set(), -1, False
    counts, frames, seen = {}, {}, set()
    spoken_observations = 0
    for event in relevant:
        timestamp = uint(event.get("monotonic_ns"), "monotonic_ns")
        if timestamp < last_ns:
            raise ValueError("events are not in timestamp order")
        last_ns = timestamp
        kind = event["event"]
        if kind == "reader_ready":
            ready_seen = True
            continue
        if not ready_seen:
            raise ValueError("highlight event precedes fixture readiness")
        session = uint(event.get("session"), "session", positive=True)
        if kind == "ui_highlight_session":
            phase = event.get("phase")
            if phase == "start":
                if session in sessions:
                    raise ValueError("duplicate session start")
                uint(event.get("chapter"), "start chapter")
                uint(event.get("sentence"), "start sentence")
                sessions.add(session)
                current = session
            elif phase == "end":
                if session not in sessions or session in ended:
                    raise ValueError("unknown or duplicate session end")
                ended.add(session)
                if session == current:
                    current = None
            else:
                raise ValueError("invalid session phase")
            continue
        if current != session or session in ended:
            raise ValueError("stale or unstarted session observation")
        counts[session] = counts.get(session, 0) + 1
        if counts[session] > 128:
            raise ValueError("observation limit exceeded")
        frame = uint(event.get("frame"), "frame", positive=True)
        if frame < frames.get(session, 0):
            raise ValueError("output frame regressed")
        frames[session] = frame
        chapter = uint(event.get("chapter"), "chapter")
        sentence = uint(event.get("sentence"), "sentence")
        if type(event.get("paused")) is not bool:
            raise ValueError("invalid paused flag")
        observed_segment = event.get("observed_segment")
        if observed_segment is not None and (
                not isinstance(observed_segment, list) or len(observed_segment) != 2
                or any(type(value) is not int for value in observed_segment)
                or observed_segment != [chapter, sentence]):
            raise ValueError("invalid observed sentence")
        key = (chapter, sentence)
        if "spoken_start" in event or "spoken_end" in event:
            if "spoken_start" not in event or "spoken_end" not in event:
                raise ValueError("incomplete spoken range")
            start, end = event["spoken_start"], event["spoken_end"]
            if start is not None or end is not None:
                start, end = uint(start, "spoken start"), uint(end, "spoken end")
                bounds = sentence_bounds.get(key)
                if bounds is None or start != bounds[0] or not start < end <= bounds[1]:
                    raise ValueError("spoken range is outside expected sentence")
                boundaries = {point for pair in allowed.get(key, set()) for point in pair}
                if end not in boundaries:
                    raise ValueError("spoken end is not an expected word boundary")
                active_start = event.get("source_start")
                if active_start is not None and end > uint(active_start, "active start"):
                    raise ValueError("spoken range extends beyond active word")
                spoken_observations += 1
        fields = [event.get(key) for key in ("source_start", "source_end", "word_start_frame", "word_end_frame")]
        if all(value is None for value in fields):
            continue
        if any(value is None for value in fields):
            raise ValueError("incomplete word observation")
        source_start, source_end, word_start, word_end = (
            uint(value, "word field") for value in fields)
        # The clock counts presented frames; the last presented frame is
        # frame - 1. At the exact start no frame of this word is confirmed,
        # while at the exact end its final frame has just been presented.
        in_word = (word_start < frame <= word_end if frame_semantics == "presented-count"
                   else word_start <= frame < word_end)
        if source_start >= source_end or not in_word:
            raise ValueError("invalid word interval")
        if observed_segment is None:
            raise ValueError("word does not match current sentence")
        key = (chapter, sentence)
        if (source_start, source_end) not in allowed.get(key, set()):
            raise ValueError("word source range is not expected for the sentence")
        seen.add((chapter, sentence, source_start, source_end))
    expected_set = {(chapter, sentence, start, end)
                    for (chapter, sentence), ranges in allowed.items() for start, end in ranges}
    if not seen:
        raise ValueError("no active word observations")
    if require_all and seen != expected_set:
        raise ValueError("not all expected word ranges were observed")
    return {"run_id": run_id, "fixture_sha256": fixture, "frame_semantics": frame_semantics, "sessions": len(sessions),
            "sampled_observations": sum(counts.values()), "spoken_range_observations": spoken_observations,
            "distinct_expected_words_observed": len(seen),
            "expected_words": len(expected_set), "all_expected_observed": seen == expected_set,
            "limitation": "UI state samples only; not pixel presentation or acoustic accuracy."}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("events", type=Path)
    parser.add_argument("expected", type=Path)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--require-all", action="store_true")
    parser.add_argument("--frame-semantics", choices=("presented-count", "legacy-next-frame"),
                        default="presented-count", help="use legacy-next-frame only for older builds")
    args = parser.parse_args()
    try:
        result = validate(json.loads(args.events.read_text()), json.loads(args.expected.read_text()),
                          args.run_id, args.require_all, args.frame_semantics)
        print(json.dumps(result, indent=2))
    except (OSError, ValueError, TypeError, json.JSONDecodeError) as error:
        parser.exit(1, f"highlight observation validation failed: {error}\n")


if __name__ == "__main__":
    main()
