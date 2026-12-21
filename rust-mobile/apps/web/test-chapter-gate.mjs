import test from 'node:test';
import assert from 'node:assert/strict';
import { ChapterGate } from './chapter-gate.js';

function fixture() {
  const events = [], cuts = [], failures = [];
  const gain = {
    setValueAtTime(value, at) { events.push({ value, at }); },
    cancelScheduledValues(at) {
      for (let i = events.length - 1; i >= 0; i--) if (events[i].at >= at) events.splice(i, 1);
    },
  };
  const context = { currentTime: 0, destination: {}, createGain() { return { gain, connect() {}, disconnect() {} }; } };
  const gate = new ChapterGate(context, checkpoint => cuts.push(checkpoint), error => failures.push(error));
  return { context, gate, events, cuts, failures };
}

test('mutes exactly at the next scheduled chapter and returns its checkpoint', () => {
  const { context, gate, events, cuts } = fixture();
  const next = { chapter: 3, start: 2, text: 'next' };
  assert.equal(gate.arm(0), true);
  gate.record({ chapter: 0, start: 4 }, 0.05);
  gate.record(next, 2.5); // chapters 1 and 2 may be non-linear/empty
  assert.deepEqual(events.at(-1), { value: 0, at: 2.5 });
  context.currentTime = 2.49;
  assert.equal(gate.check(), false);
  context.currentTime = 2.5;
  assert.equal(gate.check(), true);
  assert.deepEqual(cuts, [{ chapter: 3, start: 2 }]);
  assert.equal(gate.check(), false);
  gate.close();
});

test('arming after audio is queued schedules the same boundary; disarming before it restores output', () => {
  const { context, gate, events, cuts } = fixture();
  gate.record({ chapter: 0, start: 0 }, 0.05);
  gate.record({ chapter: 1, start: 0 }, 3);
  context.currentTime = 1;
  assert.equal(gate.arm(0), true);
  assert.deepEqual(events.at(-1), { value: 0, at: 3 });
  context.currentTime = 2;
  assert.equal(gate.disarm(), true);
  assert.equal(events.some(e => e.value === 0), false);
  assert.deepEqual(events.at(-1), { value: 1, at: 2 });
  context.currentTime = 4;
  assert.equal(gate.check(), false);
  assert.deepEqual(cuts, []);
  gate.close();
});

test('a delayed disarm applies an already-crossed deadline rather than unmuting', () => {
  const { context, gate, events, cuts } = fixture();
  const next = { chapter: 1, start: 0 };
  gate.record({ chapter: 0, start: 0 }, 0);
  gate.record(next, 1);
  gate.arm(0);
  context.currentTime = 2;
  assert.equal(gate.disarm(), false);
  assert.deepEqual(cuts, [next]);
  assert.deepEqual(events.at(-1), { value: 0, at: 1 });
  gate.close();
});

test('arming after the boundary applies the cutoff immediately and retains the first checkpoint', () => {
  const { context, gate, events, cuts } = fixture();
  const next = { chapter: 1, start: 0 };
  gate.record({ chapter: 0, start: 0 }, 0);
  gate.record(next, 1);
  gate.record({ chapter: 1, start: 3 }, 2);
  context.currentTime = 2.5;
  assert.equal(gate.arm(0), true);
  assert.deepEqual(events.at(-1), { value: 0, at: 2.5 });
  assert.deepEqual(cuts, [next]);
  gate.close();
});

test('a final chapter expires without inventing a next checkpoint', () => {
  const { gate, cuts } = fixture();
  gate.arm(4);
  gate.record({ chapter: 4, start: 0 }, 0);
  assert.equal(gate.finish(), true);
  assert.deepEqual(cuts, [null]);
  assert.equal(gate.finish(), false);
  gate.close();
});

test('gain automation failure is reported instead of claiming a cutoff', () => {
  const { gate, failures } = fixture();
  gate.output.gain.cancelScheduledValues = () => { throw new Error('unsupported'); };
  assert.equal(gate.arm(0), false);
  assert.equal(failures.length, 1);
  assert.equal(gate.deadline, null);
  gate.close();
});

test('changing a non-chapter timer does not touch gain automation', () => {
  const { gate, failures } = fixture();
  gate.output.gain.cancelScheduledValues = () => { throw new Error('unsupported'); };
  assert.equal(gate.disarm(), true);
  assert.deepEqual(failures, []);
  gate.close();
});

test('invalid or reversed chapter checkpoints fail closed without retaining source text', () => {
  const { gate, failures } = fixture();
  gate.record({ chapter: 2, start: 0, text: 'large private chapter' }, 1);
  assert.deepEqual(gate.starts[0].segment, { chapter: 2, start: 0 });
  gate.arm(2);
  gate.record({ chapter: 1, start: 0 }, 2);
  assert.equal(failures.length, 1);
  assert.equal(gate.deadline, null);
  gate.close();
});

test('retiming moves an armed cutoff and retains the next-chapter checkpoint', () => {
  const { context, gate, events, cuts } = fixture();
  gate.record({ chapter: 0, start: 0 }, 0.05);
  gate.record({ chapter: 1, start: 7 }, 4);
  assert.equal(gate.arm(0), true);
  context.currentTime = 1;
  assert.equal(gate.retimeFuture(time => 1 + (time - 1) / 2), true);
  assert.deepEqual(events.at(-1), { value: 0, at: 2.5 });
  assert.equal(events.some(event => event.value === 0 && event.at === 4), false);
  context.currentTime = 2.5;
  assert.equal(gate.check(), true);
  assert.deepEqual(cuts, [{ chapter: 1, start: 7 }]);
  gate.close();
});

test('a reached cutoff is applied before retiming and is never revived', () => {
  const { context, gate, cuts } = fixture();
  gate.record({ chapter: 0, start: 0 }, 0);
  gate.record({ chapter: 1, start: 0 }, 2);
  gate.arm(0);
  context.currentTime = 2;
  assert.equal(gate.retimeFuture(time => time + 3), false);
  assert.deepEqual(cuts, [{ chapter: 1, start: 0 }]);
  gate.close();
});

test('invalid checkpoint mappings fail before changing stored checkpoints', () => {
  const { context, gate, failures } = fixture();
  gate.record({ chapter: 0, start: 0 }, 0);
  gate.record({ chapter: 1, start: 0 }, 2);
  gate.arm(0);
  context.currentTime = 1;
  const starts = structuredClone(gate.starts);
  assert.equal(gate.retimeFuture(() => NaN), false);
  assert.deepEqual(gate.starts, starts);
  assert.equal(failures.length, 1);
  gate.close();
});

test('a planned rate change carries a chapter cutoff through the scheduled PCM', async () => {
  const { planRateChange, mapRetimedTime } = await import('./rate-retiming.js');
  const { context, gate, events, cuts } = fixture();
  const chunks = [{ start: 1, offset: 0, duration: 2, rate: 1 },
    { start: 4, offset: 0, duration: 2, rate: 1 }];
  gate.record({ chapter: 0, start: 0 }, 1);
  gate.record({ chapter: 1, start: 0 }, 4);
  gate.arm(0);
  context.currentTime = 2;
  const plan = planRateChange(chunks, 2, 2);
  assert.equal(gate.retimeFuture(time => mapRetimedTime(plan, 2, time)), true);
  assert.deepEqual(events.at(-1), { value: 0, at: 3.5 });
  context.currentTime = 3.5;
  assert.equal(gate.check(), true);
  assert.deepEqual(cuts, [{ chapter: 1, start: 0 }]);
  gate.close();
});
