const STATE_COLORS = {
  Passed: 'var(--timeline-passed)', Current: 'var(--timeline-current)', Aligned: 'var(--timeline-aligned)',
  Retained: 'var(--timeline-retained)', 'Saved audio': 'var(--timeline-retained)', Queued: 'var(--timeline-queued)', 'Partly sent': 'var(--timeline-partly-sent)',
  Preparing: 'var(--timeline-preparing)', Waiting: 'var(--timeline-waiting)', 'Could not prepare': 'var(--timeline-unavailable)',
  'Could not speak': 'var(--timeline-unavailable)',
  'Too large to cache': 'var(--timeline-unavailable)', 'Prepared earlier': 'var(--timeline-prepared-earlier)',
  'Not prepared': 'var(--timeline-pending)',
};

export function chapterStateColor(state) {
  return STATE_COLORS[state];
}

export function chapterStateLabel(state, queued) {
  if (state === 'Aligned') return queued ? 'Queued, ASR Ready' : 'ASR Ready';
  return state === 'Retained' ? 'TTS Ready' : state;
}

function rangeFrom(ranges, index) {
  let lo = 0, hi = ranges.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (ranges[mid][1] <= index) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}

export function recordPreparedSentence(ranges, index) {
  const at = rangeFrom(ranges, index - 1);
  const range = ranges[at], next = ranges[at + 1];
  if (!range || range[0] > index + 1) {
    ranges.splice(at, 0, [index, index + 1]);
  } else {
    range[0] = Math.min(range[0], index);
    range[1] = Math.max(range[1], index + 1);
    if (next && range[1] === next[0]) {
      range[1] = next[1];
      ranges.splice(at + 1, 1);
    }
  }
}

// Shared by the painted track and the seek preview. Waiting ranges are
// sorted, disjoint half-open intervals in visible sentence coordinates.
export function chapterStateAt(index, current, queued, preparing, retained, waiting, aligned, prepared, unavailable, oversized, partial, saved, currentFailed = false) {
  if (index < current) return 'Passed';
  if (index === current) {
    if (currentFailed) return 'Could not speak';
    if (!unavailable?.has(index) && !oversized?.has(index)) return 'Current';
  }
  return chapterAudioStateAt(index, queued, preparing, retained, waiting, aligned, prepared, unavailable, oversized, partial, saved);
}

export function chapterAudioStateAt(index, queued, preparing, retained = new Set(), waiting = [], aligned = new Set(), prepared = [], unavailable = null, oversized = null, partial = null, saved = null) {
  if (partial?.has(index) && !queued.has(index)) return 'Partly sent';
  if (aligned.has(index)) return 'Aligned';
  if (index === preparing && !saved?.has(index)) return 'Preparing';
  if (queued.has(index)) return 'Queued';
  if (retained.has(index)) return 'Retained';
  if (saved?.has(index)) return 'Saved audio';
  if (unavailable?.has(index)) return 'Could not prepare';
  if (oversized?.has(index)) return 'Too large to cache';
  if (waiting[rangeFrom(waiting, index)]?.[0] <= index) return 'Waiting';
  return prepared[rangeFrom(prepared, index)]?.[0] <= index ? 'Prepared earlier' : 'Not prepared';
}

// Reserve 100% for a fully confirmed count, even in long chapters.
export function chapterPercent(count, total) {
  if (total <= 0) return 0;
  return count >= total ? 100 : Math.min(99, Math.round(count / total * 100));
}

// Build the gradient and count its prepared-earlier sentences in one pass.
export function summarizeChapterTrack(total, current, queued, preparing, retained = new Set(), waiting = [], aligned = new Set(), prepared = [], unavailable = null, oversized = null, partial = null, saved = null, currentFailed = false) {
  if (!Number.isSafeInteger(total) || total <= 0) return { gradient: 'none', preparedEarlier: 0 };
  const stateAt = index => chapterStateAt(index, current, queued, preparing, retained, waiting, aligned, prepared, unavailable, oversized, partial, saved, currentFailed);
  // Only state boundaries can change the color. Avoid scanning a whole long
  // chapter for every preparation or playback notification.
  const boundaries = new Set([0, total]);
  const add = index => {
    if (Number.isSafeInteger(index) && index >= 0 && index < total) {
      boundaries.add(index); boundaries.add(index + 1);
    }
  };
  if (Number.isFinite(current)) boundaries.add(Math.max(0, Math.min(total, Math.ceil(current))));
  add(current);
  for (const index of queued) add(index);
  for (const index of partial ?? []) add(index);
  for (const index of retained) add(index);
  for (const index of saved ?? []) add(index);
  for (const index of aligned) add(index);
  for (const index of unavailable ?? []) add(index);
  for (const index of oversized ?? []) add(index);
  add(preparing);
  for (const ranges of [waiting, prepared]) {
    for (const [start, end] of ranges) {
      boundaries.add(Math.max(0, Math.min(total, start)));
      boundaries.add(Math.max(0, Math.min(total, end)));
    }
  }
  const points = [...boundaries].sort((a, b) => a - b);
  const stops = [];
  let start = 0, previousPoint = 0, preparedEarlier = 0;
  let previousState = stateAt(0), previousColor = chapterStateColor(previousState);
  for (let index = 1; index < points.length; index++) {
    const point = points[index];
    if (previousState === 'Prepared earlier') preparedEarlier += point - previousPoint;
    const state = point < total ? stateAt(point) : null;
    const color = state === null ? null : chapterStateColor(state);
    if (color !== previousColor) {
      stops.push(`${previousColor} ${start / total * 100}% ${point / total * 100}%`);
      start = point;
      previousColor = color;
    }
    previousPoint = point;
    previousState = state;
  }
  return { gradient: `linear-gradient(to right, ${stops.join(', ')})`, preparedEarlier };
}
