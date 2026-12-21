import test from 'node:test';
import assert from 'node:assert/strict';
import { PresentedAudioClock } from './audio-clock.js';
import { SleepTimer } from './sleep.js';

test('counts scheduled speech, excluding loading and underrun gaps', () => {
  const clock = new PresentedAudioClock();
  assert.equal(clock.at(10), 0);
  clock.append(12, 14);
  clock.append(16, 17);
  assert.equal(clock.at(11), 0);
  assert.equal(clock.at(13), 1);
  assert.equal(clock.at(15), 2);
  assert.equal(clock.at(16.5), 2.5);
  assert.equal(clock.at(18), 3);
  assert.equal(clock.at(12), 3);
});

test('rejects invalid or overlapping scheduled audio', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 2);
  assert.throws(() => clock.append(1.5, 3), RangeError);
  assert.throws(() => clock.append(2, 2), RangeError);
  assert.throws(() => clock.at(NaN), RangeError);
});

test('compacting during scheduling bounds memory and preserves elapsed speech', () => {
  const clock = new PresentedAudioClock();
  for (let chunk = 0; chunk < 100_000; chunk++) {
    clock.at(Math.max(0, chunk - 5));
    clock.append(chunk, chunk + 1);
    assert.ok(clock.ranges.length <= 6);
  }
  assert.equal(clock.at(100_000), 100_000);
  assert.equal(clock.ranges.length, 0);
});

test('sleep countdown is not consumed by loading, a pause or an underrun', () => {
  const clock = new PresentedAudioClock();
  const timer = new SleepTimer();
  timer.set('0.05', 0, clock.at(0)); // three seconds of presented speech
  assert.equal(timer.tick(clock.at(10), true, 0), false); // loading silence
  clock.append(11, 13);
  assert.equal(timer.tick(clock.at(12), true, 0), false);
  assert.equal(timer.tick(clock.at(12), false, 0), false); // suspended audio clock
  assert.equal(timer.tick(clock.at(20), true, 0), false); // remaining speech + underrun
  clock.append(21, 22);
  assert.equal(timer.tick(clock.at(22), true, 0), true);
});

test('retiming keeps elapsed listening time and updates the future horizon', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 3);
  clock.append(4, 6);
  clock.retimeFuture(2, t => t <= 3 ? 2 + (t - 2) / 2 : t <= 4 ? 2.5 + t - 3 : 3.5 + (t - 4) / 2);
  assert.equal(clock.at(2), 1);
  assert.equal(clock.at(2.5), 1.5);
  assert.equal(clock.at(3), 1.5);
  assert.equal(clock.at(4.5), 2.5);
  clock.append(4.5, 5);
  assert.equal(clock.at(5), 3);
});

test('source progress follows consumed audio across two live rate changes', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 3);
  assert.equal(clock.sourceAt(2), 1);
  clock.retimeFuture(2, time => 2 + (time - 2) / 2);
  assert.equal(clock.at(2.25), 1.25);
  assert.equal(clock.sourceAt(2.25), 1.5);
  clock.retimeFuture(2.25, time => 2.25 + (time - 2.25) * 4);
  assert.equal(clock.at(2.75), 1.75);
  assert.equal(clock.sourceAt(2.75), 1.75);
  assert.equal(clock.sourceAt(5), 2);
  clock.append(6, 7, 2);
  assert.equal(clock.sourceAt(6.5), 3);
});

test('a future cutover keeps the old timing until the render clock reaches it', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 3, 1, 4);
  clock.retimeFuture(1.5, time => 2 + (time - 2) / 2, 2);
  assert.equal(clock.sourceAt(1.75), 0.75);
  assert.equal(clock.sourceAt(2.125), 1.25);
  clock.retimeFuture(2.125, time => 2.25 + (time - 2.25) * 4, 2.25);
  assert.equal(clock.sourceAt(2.1875), 1.375);
  assert.equal(clock.sourceAt(2.75), 1.75);
  assert.equal(clock.chapterAt(3.25, 4), 2.25);
  assert.equal(clock.sourceAt(4), 2);
});

test('chapter time survives retiming and excludes a gap before the next chapter', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 3, 1, 4);
  clock.append(4, 6, 1, 5);
  assert.equal(clock.chapterAt(2, 4), 1);
  clock.retimeFuture(2, time => 2 + (time - 2) / 2);
  assert.equal(clock.chapterAt(2, 4), 1);
  assert.equal(clock.chapterAt(2.75, 4), 1.5);
  assert.equal(clock.chapterAt(2.75, 5), null);
  assert.equal(clock.chapterAt(3.5, 5), 0.5);
  assert.equal(clock.chapterAt(4, 5), 1);
  assert.equal(clock.at(4), 2.5);
});

test('retiming during a gap preserves the end of the last scheduled audio', () => {
  const clock = new PresentedAudioClock();
  clock.append(1, 2);
  clock.retimeFuture(5, time => time);
  assert.equal(clock.lastEnd, 2);
  clock.append(6, 7);
  assert.equal(clock.lastEnd, 7);
  assert.equal(clock.at(7), 2);
});
