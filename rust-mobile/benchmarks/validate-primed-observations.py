#!/usr/bin/env python3
"""Validate recorded grouped-playback UI observations, not audio accuracy."""
import argparse
import json
from pathlib import Path


def integer(event, key):
    value = event.get(key)
    if type(value) is not int or value < 0:
        raise ValueError(f"invalid {key}")
    return value


def load(path):
    events = json.loads(Path(path).read_text())
    if not isinstance(events, list) or not events:
        raise ValueError("empty event list")
    run_ids = {event.get("run_id") for event in events}
    if len(run_ids) != 1 or not isinstance(next(iter(run_ids)), str):
        raise ValueError("mixed or missing run IDs")
    if any(type(event.get("monotonic_ns")) is not int for event in events):
        raise ValueError("invalid event timestamps")
    return events


def active_matches(event, segment):
    """Compare UI's accepted state against independently queued timeline."""
    frame = integer(event, "frame")
    start = integer(event, "source_start")
    end = integer(event, "source_end")
    word_start = integer(event, "word_start_frame")
    word_end = integer(event, "word_end_frame")
    if event.get("observed_segment") != [segment["chapter"], segment["sentence"]]:
        return False
    if not segment["start_frame"] <= frame < segment["end_frame"]:
        return False
    return any(
        word.get("source_start") == start and word.get("source_end") == end
        and word.get("start_frame") == word_start and word.get("end_frame") == word_end
        and word_start <= frame < word_end
        for word in segment["words"]
    )


def validate_baseline(events):
    groups = [e for e in events if e.get("event") == "experimental_leokani_primed_group"]
    if len(groups) != 1:
        raise ValueError("expected exactly one grouped synthesis")
    group = groups[0]
    chapter = integer(group, "chapter")
    first = integer(group, "first_sentence")
    second = integer(group, "second_sentence")
    transition = integer(group, "transition_sample")
    samples = integer(group, "samples")
    if second != first + 1 or not 0 < transition < samples:
        raise ValueError("invalid group structure")
    queued = [e for e in events if e.get("event") == "experimental_primed_segment_queued"]
    matches = [[e for e in queued if e.get("chapter") == chapter and e.get("sentence") == sentence]
               for sentence in (first, second)]
    if any(len(group) != 1 for group in matches):
        raise ValueError("missing or duplicated grouped segment")
    left, right = (group[0] for group in matches)
    if (integer(left, "end_frame") - integer(left, "start_frame") != transition
            or integer(right, "start_frame") != left["end_frame"]
            or integer(right, "end_frame") - right["start_frame"] != samples - transition):
        raise ValueError("queued segments do not reconstruct grouped PCM length")
    observations = [e for e in events if e.get("event") == "experimental_primed_ui_observed"
                    and e.get("source_start") is not None]
    counts = []
    for segment in (left, right):
        relevant = [event for event in observations
                    if event.get("chapter") == segment["chapter"] and event.get("sentence") == segment["sentence"]]
        if not relevant or not all(active_matches(event, segment) for event in relevant):
            raise ValueError("grouped UI word observation does not match its queued segment")
        counts.append(len(relevant))
    return {"sentences": [first, second], "sample_counts": [transition, samples - transition],
            "matching_active_observations": counts}


def validate_seek(events):
    group = next(e for e in events if e.get("event") == "experimental_leokani_primed_group")
    old = next(e for e in events if e.get("event") == "experimental_primed_ui_observed"
               and e.get("sentence") == group["first_sentence"] and e.get("source_start") is not None)
    starts = [e for e in events if e.get("event") == "experimental_primed_ui_session"
              and e.get("phase") == "start" and e.get("session") != old.get("session")
              and e.get("monotonic_ns", 0) > old["monotonic_ns"]]
    if len(starts) != 1:
        raise ValueError("expected one new session after seek")
    start = starts[0]
    if start.get("chapter") != group["chapter"] or start.get("sentence") != group["second_sentence"]:
        raise ValueError("seek restarted at the wrong sentence")
    stale = [e for e in events if e.get("event") == "experimental_primed_ui_observed"
             and e.get("session") == old.get("session") and e["monotonic_ns"] > start["monotonic_ns"]]
    if stale:
        raise ValueError("old session updated UI after restart")
    queue = [e for e in events if e.get("event") == "experimental_primed_segment_queued"
             and e.get("chapter") == start["chapter"] and e.get("sentence") == start["sentence"]
             and e["monotonic_ns"] > start["monotonic_ns"]]
    observations = [e for e in events if e.get("event") == "experimental_primed_ui_observed"
                    and e.get("session") == start.get("session") and e.get("source_start") is not None]
    if len(queue) != 1 or queue[0].get("start_frame") != 0 or not observations:
        raise ValueError("new session did not queue and observe selected sentence from frame zero")
    if not all(active_matches(event, queue[0]) for event in observations):
        raise ValueError("new session word does not match selected queued segment")
    return {"old_session": old["session"], "new_session": start["session"],
            "selected_sentence": start["sentence"], "matching_active_observations": len(observations)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline_events")
    parser.add_argument("seek_events")
    args = parser.parse_args()
    try:
        print(json.dumps({"baseline": validate_baseline(load(args.baseline_events)),
                          "seek": validate_seek(load(args.seek_events))}, indent=2))
    except (OSError, ValueError, TypeError, KeyError, StopIteration, json.JSONDecodeError) as error:
        parser.exit(1, f"validation failed: {error}\n")


if __name__ == "__main__":
    main()
