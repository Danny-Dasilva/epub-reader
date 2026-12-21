import test from 'node:test';
import assert from 'node:assert/strict';
import { mapRetimedTime, planRateChange } from './rate-retiming.js';

const close = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-10, `${actual} != ${expected}`);

test('retimes an active chunk and contiguous queued speech without replaying audio', () => {
  const first = { start: 10, offset: 0, duration: 2, rate: 1 };
  const second = { start: 12, offset: 0, duration: 3, rate: 1 };
  const plan = planRateChange([first, second], 10.75, 2);
  assert.equal(plan[0].chunk, first);
  close(plan[0].offset, 0.75);
  close(plan[0].start, 10.75);
  close(plan[0].end, 11.375);
  close(plan[1].start, plan[0].end);
  close(plan[1].end, 12.875);
  assert.deepEqual(first, { start: 10, offset: 0, duration: 2, rate: 1 });
});

test('preserves genuine gaps and handles a rate change while waiting', () => {
  const chunks = [{ start: 1, offset: 0, duration: 1, rate: 1 },
    { start: 3, offset: 0, duration: 2, rate: 1 }, { start: 6, offset: 0, duration: 1, rate: 1 }];
  const plan = planRateChange(chunks, 2.5, 0.5);
  assert.equal(plan.length, 2);
  close(plan[0].start, 3);
  close(plan[0].end, 7);
  close(plan[1].start, 8);
  close(plan[1].end, 10);
});

test('repeated changes continue from the existing offset and exact boundary', () => {
  const first = planRateChange([{ start: 1, offset: 0, duration: 4, rate: 1 }], 2, 2);
  const second = planRateChange(first, 2.5, 0.5);
  close(second[0].offset, 2);
  close(second[0].start, 2.5);
  close(second[0].end, 6.5);
  assert.deepEqual(planRateChange(second, 6.5, 1), []);
});

test('invalid or overlapping chunks fail without mutating the queue', () => {
  const chunks = [{ start: 1, offset: 0, duration: 2, rate: 1 },
    { start: 2, offset: 0, duration: 1, rate: 1 }];
  const before = structuredClone(chunks);
  assert.throws(() => planRateChange(chunks, 1.5, 2), RangeError);
  assert.deepEqual(chunks, before);
  for (const rate of [0, 3, NaN, Infinity]) assert.throws(() => planRateChange([], 0, rate), RangeError);
  assert.throws(() => planRateChange([{ start: 0, offset: 1, duration: 1, rate: 1 }], 0, 1), RangeError);
});


test('maps chapter and completion checkpoints across speech and gaps', () => {
  const chunks = [{ start: 1, offset: 0, duration: 2, rate: 1 },
    { start: 4, offset: 0, duration: 2, rate: 1 }];
  const plan = planRateChange(chunks, 2, 2);
  close(mapRetimedTime(plan, 2, 2), 2);
  close(mapRetimedTime(plan, 2, 3), 2.5);
  close(mapRetimedTime(plan, 2, 3.5), 3);
  close(mapRetimedTime(plan, 2, 4), 3.5);
  close(mapRetimedTime(plan, 2, 6), 4.5);
  close(mapRetimedTime(plan, 2, 7), 5.5);
  assert.throws(() => mapRetimedTime(plan, 2, 1), RangeError);
});
