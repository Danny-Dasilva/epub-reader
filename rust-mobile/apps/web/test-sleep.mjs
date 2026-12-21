import test from 'node:test';
import assert from 'node:assert/strict';
import { SleepTimer } from './sleep.js';

test('countdown follows audio time and does not consume paused time', () => {
  const timer = new SleepTimer();
  timer.set('5', 0, 0);
  assert.equal(timer.tick(100, true, 0), false);
  assert.equal(timer.remaining, 200);
  assert.equal(timer.tick(100, false, 0), false);
  assert.equal(timer.tick(299, true, 0), false);
  assert.equal(timer.tick(300, true, 0), true);
  assert.equal(timer.mode, 'off');
});

test('audio presented before a pause is counted even when the timer tick runs later', () => {
  const timer = new SleepTimer();
  timer.set('5', 0, 0);
  assert.equal(timer.tick(299, true, 0), false);
  // The last second reached the audio device before suspend completed, but
  // the browser did not run its timer callback until after it was paused.
  assert.equal(timer.tick(300, false, 0), true);
  assert.equal(timer.mode, 'off');
});

test('loading and paused time do not consume the rendered-audio countdown', () => {
  const timer = new SleepTimer();
  timer.set('5', 0, 0);
  timer.tick(0, true, 0); // model still loading
  timer.tick(0, false, 0); // paused before speech
  assert.equal(timer.remaining, 300);
  timer.tick(2, true, 0);
  timer.tick(2, false, 0);
  timer.tick(2, false, 0);
  assert.equal(timer.remaining, 298);
});

test('chapter timer expires only after playback enters another chapter', () => {
  const timer = new SleepTimer();
  timer.set('chapter', 2, 0);
  assert.equal(timer.tick(20, true, 2), false);
  assert.equal(timer.tick(20, false, 3), false);
  assert.equal(timer.tick(21, true, 3), true);
});

test('manual chapter navigation carries chapter sleep to the new chapter', () => {
  const timer = new SleepTimer();
  timer.set('chapter', 1, 0);
  timer.selectChapter(0);
  assert.equal(timer.mode, 'chapter');
  assert.equal(timer.chapter, 0);
  assert.equal(timer.tick(10, true, 0), false);
  assert.equal(timer.tick(11, true, 1), true);
  assert.equal(timer.mode, 'off');
  assert.equal(timer.navigate(2), false);
  assert.equal(timer.mode, 'off');
  timer.set('chapter', 1, 0);
  assert.equal(timer.navigate(2), true);
  assert.equal(timer.mode, 'off');
  timer.set('5', 1, 0);
  timer.tick(100, true, 1);
  timer.selectChapter(2);
  assert.equal(timer.navigate(2), false);
  assert.equal(timer.remaining, 200);
});

test('a new audio context does not subtract a negative duration', () => {
  const timer = new SleepTimer();
  timer.set('5', 0, 120);
  assert.equal(timer.tick(1, true, 0), false);
  assert.equal(timer.remaining, 300);
  assert.equal(timer.tick(2, true, 0), false);
  assert.equal(timer.remaining, 299);
});

test('countdown retains presented audio across a stop and a new context', () => {
  const timer = new SleepTimer();
  timer.set('5', 0, 0);
  timer.tick(100, true, 0);
  timer.tick(103, false, 0); // final sample when a seek stops the old context
  timer.tick(null, false, 1);
  timer.tick(0, true, 1); // replacement context begins after navigation
  timer.tick(2, true, 1);
  assert.equal(timer.remaining, 195);
});
