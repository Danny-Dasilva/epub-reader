/** Cumulative scheduled audio that has reached the Web Audio rendering clock. */
export class PresentedAudioClock {
  constructor() {
    this.ranges = [];
    this.completed = 0;
    this.sourceCompleted = 0;
    this.chapter = null;
    this.chapterStart = 0;
    this.lastTime = 0;
    this.lastEnd = 0;
  }

  append(start, end, rate = 1, chapter = null) {
    if (!Number.isFinite(start) || !Number.isFinite(end) || start < this.lastEnd || end <= start ||
        !Number.isFinite(rate) || rate <= 0) {
      throw new RangeError('Audio ranges must be ordered, finite and nonempty');
    }
    this.ranges.push({ start, end, rate, chapter });
    this.lastEnd = end;
  }

  sample(time) {
    if (!Number.isFinite(time) || time < 0) throw new RangeError('Invalid audio clock');
    // A clock regression must not make already presented audio disappear.
    time = Math.max(time, this.lastTime);
    this.lastTime = time;
    while (this.ranges.length && this.ranges[0].end <= time) {
      const completed = this.ranges.shift();
      this.enterChapter(completed.chapter);
      const duration = completed.end - completed.start;
      this.completed += duration;
      this.sourceCompleted += duration * completed.rate;
    }
    const active = this.ranges[0];
    const elapsed = active ? Math.max(0, Math.min(time, active.end) - active.start) : 0;
    const rate = active?.rate ?? 1;
    if (elapsed > 0) this.enterChapter(active.chapter);
    return { elapsed: this.completed + elapsed, source: this.sourceCompleted + elapsed * rate, rate };
  }

  at(time) { return this.sample(time).elapsed; }
  sourceAt(time) { return this.sample(time).source; }
  chapterAt(time, chapter) {
    const elapsed = this.at(time);
    return this.chapter === chapter ? elapsed - this.chapterStart : null;
  }

  enterChapter(chapter) {
    if (this.chapter === chapter) return;
    this.chapter = chapter;
    this.chapterStart = this.completed;
  }

  /** Preserve elapsed listening time while moving unpresented ranges. */
  retimeFuture(time, mapTime, cutover = time) {
    if (!Number.isFinite(time) || time < this.lastTime || !Number.isFinite(cutover) ||
        cutover < time || typeof mapTime !== 'function') {
      throw new RangeError('Invalid audio clock retiming');
    }
    this.sample(time);
    const remaining = [];
    let previousEnd = cutover;
    for (const range of this.ranges) {
      // The render thread may still be presenting the old schedule.
      if (range.start < cutover) remaining.push({ ...range, end: Math.min(range.end, cutover) });
      if (range.end <= cutover) continue;
      const start = range.start <= cutover ? cutover : mapTime(range.start);
      const end = mapTime(range.end);
      if (!Number.isFinite(start) || !Number.isFinite(end) || start < previousEnd || end <= start) {
        throw new RangeError('Invalid retimed audio range');
      }
      previousEnd = end;
      const sourceLeft = (range.end - Math.max(cutover, range.start)) * range.rate;
      remaining.push({ start, end, rate: sourceLeft / (end - start), chapter: range.chapter });
    }
    this.ranges = remaining;
    this.lastEnd = remaining.at(-1)?.end ?? this.lastEnd;
  }
}
