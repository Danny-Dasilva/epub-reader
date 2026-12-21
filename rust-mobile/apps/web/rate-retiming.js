/**
 * Plan a change to a bounded queue of Web Audio buffers. Times are rendering
 * clock seconds; offsets and durations are source-audio seconds. This module
 * does not touch AudioNodes: callers must apply a complete plan atomically to
 * output, word timing, completion markers and chapter cutoffs.
 *
 * A pending gap is preserved in wall-clock time. Already presented material
 * is omitted; an active buffer resumes at its exact source offset. The input
 * remains untouched when any part of the schedule is invalid.
 */
export function planRateChange(chunks, now, newRate) {
  if (!Array.isArray(chunks) || !Number.isFinite(now) || now < 0 ||
      !Number.isFinite(newRate) || newRate < 0.5 || newRate > 2) {
    throw new RangeError('Invalid rate change');
  }
  let previousEnd = 0;
  const valid = chunks.map(chunk => {
    const { start, offset, duration, rate } = chunk ?? {};
    if (![start, offset, duration, rate].every(Number.isFinite) || start < previousEnd ||
        offset < 0 || duration <= offset || rate < 0.5 || rate > 2) {
      throw new RangeError('Invalid audio schedule');
    }
    const end = start + (duration - offset) / rate;
    if (!Number.isFinite(end) || end <= start) throw new RangeError('Invalid audio schedule');
    previousEnd = end;
    return { chunk, start, end, offset, duration, rate };
  });
  const result = [];
  let priorOriginalEnd = null, priorNewEnd = null;
  for (const item of valid) {
    if (item.end <= now) continue;
    const active = item.start <= now;
    const offset = active ? Math.min(item.duration, item.offset + (now - item.start) * item.rate) : item.offset;
    // Floating point rounding at a boundary can consume the last sample.
    if (offset >= item.duration) continue;
    const start = active ? now : priorOriginalEnd === null ? item.start :
      priorNewEnd + (item.start - priorOriginalEnd);
    const end = start + (item.duration - offset) / newRate;
    if (!Number.isFinite(end) || end <= start) throw new RangeError('Invalid retimed audio schedule');
    result.push({ chunk: item.chunk, start, end, offset, duration: item.duration, rate: newRate });
    priorOriginalEnd = item.end;
    priorNewEnd = end;
  }
  return result;
}

/** Map a future rendering-clock checkpoint through a previously made plan. */
export function mapRetimedTime(plan, now, time) {
  if (!Array.isArray(plan) || !Number.isFinite(now) || now < 0 || !Number.isFinite(time) || time < now) {
    throw new RangeError('Invalid retimed checkpoint');
  }
  let originalEnd = null, retimedEnd = null;
  for (const item of plan) {
    const original = item.chunk;
    const oldEnd = original.start + (original.duration - original.offset) / original.rate;
    const effectiveStart = Math.max(now, original.start);
    if (time < effectiveStart) return originalEnd === null ? time : retimedEnd + (time - originalEnd);
    if (time <= oldEnd) return item.start + (time - effectiveStart) * original.rate / item.rate;
    originalEnd = oldEnd;
    retimedEnd = item.end;
  }
  return originalEnd === null ? time : retimedEnd + (time - originalEnd);
}
