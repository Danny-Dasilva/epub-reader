#!/usr/bin/env python3
"""Summarize opt-in AudioTrack snapshots, not audible gaps."""
import argparse
import json
import sys


def analyze(lines, run_id):
    events = []
    for line in lines:
        try:
            item = json.loads(line)
        except (TypeError, ValueError):
            continue
        if isinstance(item, dict) and item.get('run_id') == run_id and item.get('event') in ('trace_output_segment', 'trace_output_end'):
            events.append(item)
    if not events:
        raise ValueError('no matching output trace events')
    last_time, last_boundary, last_index = -1, -1, -1
    last_underruns = last_rate = None
    ended = False
    rows = []
    for item in events:
        if ended:
            raise ValueError('event after final snapshot')
        timestamp = item.get('monotonic_ns')
        boundary, rate, head, underruns = (item.get(k) for k in ('boundary_frame', 'sample_rate', 'head_frame', 'underruns'))
        if (type(timestamp) is not int or timestamp < last_time or type(boundary) is not int or boundary < last_boundary
                or type(rate) is not int or rate <= 0 or last_rate is not None and rate != last_rate
                or head is not None and (type(head) is not int or head < 0)
                or underruns is not None and (type(underruns) is not int or underruns < 0)):
            raise ValueError('invalid or regressing output snapshot')
        is_end = item['event'] == 'trace_output_end'
        if not is_end:
            index, frames = item.get('segment_index'), item.get('segment_frames')
            if type(index) is not int or index != last_index + 1 or index >= 64 or type(frames) is not int or frames <= 0:
                raise ValueError('invalid segment index or length')
            if last_index >= 0 and boundary != previous_end:
                raise ValueError('segment frame ranges are not contiguous')
            previous_end = boundary + frames
            last_index = index
        else:
            ended = True
            if last_index >= 0 and boundary < previous_end:
                raise ValueError('end precedes last captured segment')
        if underruns is not None and last_underruns is not None and underruns < last_underruns:
            raise ValueError('underrun count regressed')
        delta = (underruns - last_underruns if underruns is not None and last_underruns is not None else None)
        row = {'event': item['event'], 'segment_index': item.get('segment_index'),
               'chapter': item.get('chapter'), 'sentence': item.get('sentence'),
               'boundary_frame': boundary, 'head_frame': head,
               'estimated_unpresented_ms': (boundary - head) * 1000 / rate if head is not None and head <= boundary else None,
               'head_past_boundary': head is not None and head > boundary,
               'underruns': underruns, 'underruns_since_previous_snapshot': delta}
        if is_end:
            row.update({key: item.get(key) for key in ('session_alive', 'output_failed', 'producer_error')})
        rows.append(row)
        last_time, last_boundary, last_rate, last_underruns = timestamp, boundary, rate, underruns
    return {'run_id': run_id, 'snapshots': rows, 'final_snapshot_seen': ended,
            'limitations': ['playback head and underrun counts are separate non-atomic observations',
                            'headroom estimates are not audible output, gap duration, or transition quality',
                            'counts between snapshots cannot localize underruns to a seam and may include startup or silence',
                            'diagnostic JNI reads and logging may perturb timing; trace is capped at 64 segments',
                            'final snapshot precedes drain and does not prove completion']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run_id')
    parser.add_argument('log')
    args = parser.parse_args()
    try:
        with open(args.log, encoding='utf8') as source:
            result = analyze(source, args.run_id)
    except (OSError, ValueError) as exc:
        print(f'error: {exc}', file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2))
    return 0


if __name__ == '__main__':
    sys.exit(main())
