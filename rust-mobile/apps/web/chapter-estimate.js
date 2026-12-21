// Only completed audio informs the average pace.
export function rememberDuration(samples, seconds) {
  if (!Number.isFinite(seconds) || seconds < 0.25 || seconds > 120) return;
  samples.push(seconds);
  if (samples.length > 32) samples.shift();
}

export function averageSentenceDuration(samples) {
  return samples.length ? samples.reduce((sum, value) => sum + value, 0) / samples.length : 5;
}

function estimateUnknown(count, bytes, average) {
  if (count <= 0) return 0;
  // Match the text-based estimate used by the native readers.
  return bytes === undefined ? count * average : (count * 850 + bytes * 55) / 1000;
}

function sentenceBytes(chapter, index) {
  const offsets = chapter.textOffsets;
  return offsets ? offsets[index + 1] - offsets[index] : undefined;
}

export function unpreparedSentenceDuration(chapter, index, samples) {
  return estimateUnknown(1, sentenceBytes(chapter, index), averageSentenceDuration(samples));
}

function estimateRange(chapter, start, end, average, known) {
  const offsets = chapter.textOffsets;
  let bytes = offsets ? offsets[end] - offsets[start] : undefined;
  let count = end - start;
  let measured = 0;
  for (const [index, duration] of known ?? []) {
    if (index < start || index >= end) continue;
    count--;
    measured += duration.seconds;
    if (offsets) bytes -= sentenceBytes(chapter, index);
  }
  return { seconds: measured + estimateUnknown(count, bytes, average), rough: count > 0 };
}

export function estimateRemaining(layout, chapterIndex, passed, samples, known, later) {
  const current = layout.chapters[chapterIndex];
  if (!current) return null;
  const chapterRemaining = Math.max(0, current.length - Math.max(0, passed));
  const allFollowing = layout.total - current.before - current.length;
  const scope = allFollowing > current.spokenAfter ? 'Narration left' : 'Book left';
  const average = averageSentenceDuration(samples);
  const chapter = estimateRange(current, current.length - chapterRemaining, current.length, average, known);
  const laterUnknown = current.spokenAfter - (later?.count ?? 0);
  const laterBytes = current.spokenBytesAfter === undefined ? undefined : current.spokenBytesAfter - (later?.bytes ?? 0);
  const remainingLater = estimateUnknown(laterUnknown, laterBytes, average) + (later?.seconds ?? 0);
  return { chapter: chapter.seconds, narration: chapter.seconds + remainingLater, scope,
    roughChapter: chapter.rough, roughNarration: chapter.rough || laterUnknown > 0 };
}

// Only measured audio contributes to a lower bound. Unknown sentences
// cannot extend it, and elapsed time only consumes the current sentence.
function unroundedRemainingMinimum(known, start, rate, elapsed, later) {
  if (!Number.isFinite(rate) || rate <= 0) return null;
  let total = (later?.seconds ?? 0) / rate;
  let hasMinimum = later?.hasMinimum ?? false;
  for (const [index, duration] of known ?? []) {
    if (index < start) continue;
    const scaled = duration.seconds / rate;
    total += index === start ? Math.max(0, scaled - elapsed) : scaled;
    hasMinimum ||= duration.minimum;
  }
  return hasMinimum ? total : null;
}

export function remainingMinimum(known, start, rate, elapsed = 0, later) {
  const minimum = unroundedRemainingMinimum(known, start, rate, elapsed, later);
  return minimum === null ? null : Math.floor(minimum);
}

export function chapterMinimumTotal(known, start, rate, elapsed, position) {
  const minimum = unroundedRemainingMinimum(known, start, rate, elapsed);
  return minimum === null ? null : Math.floor(position + minimum);
}

export function formatRemainingDuration(estimate, minimum = null) {
  if (minimum === 0) return 'unknown';
  return minimum === null ? `~${formatDuration(estimate)}` : `at least ${formatDuration(minimum)}`;
}

export function formatDuration(seconds) {
  const value = Math.max(0, Math.ceil(seconds));
  const hours = Math.floor(value / 3600), minutes = Math.floor(value % 3600 / 60), remainder = value % 60;
  if (hours) return `${hours}h ${minutes}m`;
  if (minutes) return `${minutes}m ${remainder}s`;
  return `${remainder}s`;
}

/** Rough position and pace from complete sentence durations, excluding stalls. */
export function estimateChapterDetails(chapter, passed, samples, playbackRate, currentElapsed = 0, known) {
  if (!chapter || !Number.isFinite(playbackRate) || playbackRate <= 0) return null;
  const total = chapter.length;
  const completed = Number.isFinite(passed) ? Math.max(0, Math.min(total, passed)) : 0;
  const average = averageSentenceDuration(samples);
  if (!Number.isFinite(average) || average <= 0) return null;
  const duration = completed < total
    ? known?.get(completed)?.seconds ?? estimateUnknown(1, sentenceBytes(chapter, completed), average) : 0;
  const current = completed < total && Number.isFinite(currentElapsed)
    ? Math.max(0, Math.min(duration / playbackRate, currentElapsed)) : 0;
  return { elapsed: estimateRange(chapter, 0, completed, average, known).seconds / playbackRate + current,
    total: estimateRange(chapter, 0, total, average, known).seconds / playbackRate,
    sentencesPerMinute: 60 * playbackRate / average };
}

export function formatClock(seconds) {
  const value = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(value / 3600), minutes = Math.floor(value % 3600 / 60), remainder = value % 60;
  return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${String(remainder).padStart(2, '0')}`
    : `${minutes}:${String(remainder).padStart(2, '0')}`;
}
