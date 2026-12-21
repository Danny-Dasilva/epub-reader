/** Countdown uses the audio clock so pauses don't consume the timer. */
export class SleepTimer {
  set(value, chapter, clock) {
    this.mode = value;
    this.chapter = chapter;
    this.remaining = value === 'off' || value === 'chapter' ? 0 : Number(value) * 60;
    this.lastClock = clock;
  }
  /** Follow a chapter chosen directly by the reader. */
  selectChapter(chapter) {
    if (this.mode === 'chapter') this.chapter = chapter;
  }
  /** Crossing the target while stepping through narration expires the timer. */
  navigate(chapter) {
    if (this.mode !== 'chapter' || chapter === this.chapter) return false;
    this.set('off', chapter, null);
    return true;
  }
  tick(clock, playing, chapter) {
    if (!this.mode || this.mode === 'off') return false;
    if (this.mode === 'chapter') {
      if (playing && chapter !== this.chapter) { this.set('off', chapter, clock); return true; }
      return false;
    }
    if (clock != null && this.lastClock != null) {
      // The clock already excludes silence and suspended time. A timer tick
      // may run after suspension even though audio advanced since its last
      // sample, so the current playing state must not discard that audio.
      // A recreated audio context resets its clock; never subtract negative time.
      this.remaining -= Math.max(0, clock - this.lastClock);
    }
    this.lastClock = clock;
    if (this.remaining <= 0) { this.set('off', chapter, clock); return true; }
    return false;
  }
}
