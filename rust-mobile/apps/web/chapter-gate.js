/**
 * Mutes queued output at a chapter boundary on the Web Audio rendering clock.
 * A later callback closes the session and supplies a restart checkpoint; the
 * gain automation still holds if browser task timers are throttled.
 */
export class ChapterGate {
  constructor(context, onCut, onFailure) {
    this.context = context;
    this.onCut = onCut;
    this.onFailure = onFailure;
    this.output = context.createGain();
    this.output.connect(context.destination);
    this.starts = [];
    this.invalid = false;
    this.lastStart = -1;
    this.deadline = null;
    this.timer = null;
    this.closed = false;
  }

  record(segment, start) {
    if (this.closed) return;
    if (!segment || !Number.isInteger(segment.chapter) || segment.chapter < 0 ||
        !Number.isInteger(segment.start) || segment.start < 0 || !Number.isFinite(start) ||
        start < this.lastStart || (this.starts.length && segment.chapter < this.starts.at(-1).segment.chapter)) {
      this.invalid = true;
      if (this.deadline) this.fail(new Error('Invalid chapter checkpoint'));
      return;
    }
    this.lastStart = start;
    // `start` is the previous chapter's scheduled end (or the initial
    // scheduled start). Record it before next-chapter synthesis so a slow
    // inference cannot delay a cutoff. Many sentence-level segments can share
    // a chapter; only the first is needed for the restart checkpoint.
    if (this.starts.at(-1)?.segment.chapter !== segment.chapter) {
      // Do not retain chapter text or synthesized PCM for the whole book.
      this.starts.push({ segment: { chapter: segment.chapter, start: segment.start }, start });
    }
    this.schedule();
  }

  arm(chapter) {
    if (this.closed || !Number.isInteger(chapter)) return false;
    if (this.deadline && this.check()) return false;
    if (this.invalid) { this.fail(new Error('Invalid chapter checkpoint')); return false; }
    if (!this.clearAutomation()) return false;
    this.deadline = { chapter, boundary: null, checkpoint: null };
    return this.schedule();
  }

  /** Returns false if the deadline had already been reached and was applied. */
  disarm() {
    if (!this.deadline) return !this.closed;
    if (this.check()) return false;
    this.deadline = null;
    this.cancelTimer();
    return this.clearAutomation();
  }

  schedule() {
    const state = this.deadline;
    if (!state || state.boundary !== null || this.closed) return !this.closed;
    // Narration traverses chapter indices in ascending order; skipping a
    // non-linear chapter does not alter that ordering.
    const next = this.starts.find(entry => entry.segment.chapter > state.chapter);
    if (!next) return true;
    try {
      const now = this.context.currentTime;
      this.output.gain.setValueAtTime(0, Math.max(now, next.start));
      state.boundary = next.start;
      state.checkpoint = next.segment;
      if (!this.check()) this.watch(state);
      return true;
    } catch (error) {
      this.fail(error);
      return false;
    }
  }

  check() {
    const state = this.deadline;
    if (this.closed || !state || state.boundary === null || this.context.currentTime < state.boundary) return false;
    this.deadline = null;
    this.cancelTimer();
    this.onCut(state.checkpoint, state.boundary);
    return true;
  }

  /** Move future checkpoints after the output schedule has been retimed. */
  retimeFuture(mapTime) {
    if (this.closed || typeof mapTime !== 'function') return false;
    // A cutoff already reached belongs to the old schedule and must not be
    // undone by a late speed-change event.
    if (this.check()) return false;
    const now = this.context.currentTime;
    let last = -1;
    let starts, lastStart;
    try {
      const map = time => time > now ? mapTime(time) : time;
      starts = this.starts.map(entry => {
        const start = map(entry.start);
        if (!Number.isFinite(start) || start < last || (entry.start > now && start < now)) {
          throw new RangeError('Invalid retimed chapter checkpoint');
        }
        last = start;
        return { ...entry, start };
      });
      lastStart = this.lastStart < 0 ? this.lastStart : map(this.lastStart);
      if (!Number.isFinite(lastStart) || lastStart < last ||
          (this.lastStart > now && lastStart < now)) {
        throw new RangeError('Invalid retimed chapter checkpoint');
      }
    } catch (error) {
      this.fail(error);
      return false;
    }
    if (this.deadline && !this.clearAutomation()) return false;
    this.cancelTimer();
    this.starts = starts;
    this.lastStart = lastStart;
    if (this.deadline) {
      this.deadline.boundary = null;
      this.deadline.checkpoint = null;
    }
    return this.schedule();
  }

  finish() {
    if (this.closed || !this.deadline) return false;
    const state = this.deadline;
    this.deadline = null;
    this.cancelTimer();
    this.onCut(state.checkpoint, state.boundary);
    return true;
  }

  watch(state) {
    this.cancelTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      if (!this.closed && this.deadline === state && !this.check()) this.watch(state);
    }, 25);
  }

  cancelTimer() {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  clearAutomation() {
    if (this.closed) return false;
    try {
      const now = this.context.currentTime;
      this.output.gain.cancelScheduledValues(now);
      this.output.gain.setValueAtTime(1, now);
      return true;
    } catch (error) {
      this.fail(error);
      return false;
    }
  }

  fail(error) {
    this.deadline = null;
    this.cancelTimer();
    this.onFailure(error);
  }

  close() {
    this.closed = true;
    this.deadline = null;
    this.cancelTimer();
    try { this.output.disconnect(); } catch {}
  }
}
