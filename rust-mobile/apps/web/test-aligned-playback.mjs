import test from 'node:test';
import assert from 'node:assert/strict';
import { playAlignedSegments } from './aligned-playback.js';
import { isVisibleSegment, setSpokenWord, utf8RangeToUtf16 } from './word-highlight.js';

test('model-duration ranges are scheduled with the exact PCM and partial warning', async () => {
  const expected = [{ sourceStart: 0, sourceEnd: 2, startFrame: 1, endFrame: 3 }];
  const output = [], abort = new AbortController();
  const model = { sampleRate: 24000, close() {}, async synthesizeAligned() {
    return { pcm: new Float32Array([0.1, 0.2, 0.3]), timing: { ranges: expected, warning: 'Some words in this sentence cannot be highlighted.' } };
  } };
  await playAlignedSegments({ segments: [{ text: 'Hi there' }], model, signal: abort.signal,
    isCurrent: () => true, getAligner: () => { throw Error('CTC must not run'); }, setStream() {},
    enqueue: async (...args) => output.push(args) });
  assert.equal(output.length, 1);
  assert.equal(output[0][2].length, 3);
  assert.equal(output[0][3], expected);
  assert.match(output[0][5], /some words/i);
});

test('bad model-duration ranges preserve audio and withhold highlighting', async () => {
  const output = [], abort = new AbortController();
  const model = { sampleRate: 24000, close() {}, async synthesizeAligned() {
    return { pcm: new Float32Array([0.1, 0.2]), timing: { ranges: [{ sourceStart: 0, sourceEnd: 1, startFrame: 0, endFrame: 3 }] } };
  } };
  await playAlignedSegments({ segments: [{ text: 'Hi' }], model, signal: abort.signal,
    isCurrent: () => true, getAligner: () => { throw Error('CTC must not run'); }, setStream() {},
    enqueue: async (...args) => output.push(args) });
  assert.equal(output[0][2].length, 2);
  assert.equal(output[0][3], null);
  assert.match(output[0][5], /unavailable/i);
});

function setup(chunksFor, align) {
  let active = true;
  const abort = new AbortController(), output = [], warnings = [], requests = [];
  const model = { sampleRate: 24000, stream(text) {
    requests.push(text);
    return { cancel() {}, async *[Symbol.asyncIterator]() { for (const chunk of chunksFor(text)) yield chunk; } };
  } };
  const aligner = { align };
  return { output, warnings, requests, abort, stop() { active = false; abort.abort(); },
    run(segments) { return playAlignedSegments({ segments, model, signal: abort.signal,
      isCurrent: () => active, getAligner: async () => aligner, setStream() {},
      enqueue: async (index, segment, pcm, ranges, first, warning) => {
        output.push({ index, segment, pcm: [...pcm], ranges, first, warning });
        if (first && warning) warnings.push(warning);
      } }); } };
}

test('non-finite model samples never reach alignment or output', async () => {
  for (const value of [NaN, Infinity, -Infinity]) {
    let aligned = false;
    const s = setup(() => [new Float32Array([1, value, 2])], async () => { aligned = true; return []; });
    await assert.rejects(s.run([{ chapter: 0, start: 0, text: 'bad' }]), /invalid audio/);
    assert.equal(aligned, false);
    assert.deepEqual(s.output, []);
  }
});

test('a late invalid chunk preserves only the earlier valid audio', async () => {
  const s = setup(() => [new Float32Array([1, 2]), new Float32Array([3, NaN])],
    async () => { throw new Error('partial audio must not be aligned'); });
  await assert.rejects(s.run([{ chapter: 0, start: 0, text: 'bad' }]), /invalid audio/);
  assert.deepEqual(s.output.map(item => item.pcm), [[1, 2]]);
  assert.equal(s.output[0].ranges, null);
  assert.match(s.output[0].warning, /highlighting unavailable.*incomplete speech/i);
});

test('an invalid chunk after oversize fallback does not publish any of that chunk', async () => {
  const prefix = new Float32Array(24_000 * 20 + 1).fill(0.25);
  const s = setup(() => [prefix, new Float32Array([0.5, Infinity])],
    async () => { throw new Error('long audio must not be aligned'); });
  await assert.rejects(s.run([{ chapter: 0, start: 0, text: 'long' }]), /invalid audio/);
  assert.deepEqual(s.output.map(item => item.pcm.length), [24_000 * 20, 1]);
  assert.ok(s.output.every(item => item.pcm.every(sample => sample === 0.25)));
});

test('aligns the exact generated sentence without dropping samples', async () => {
  const ranges = [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 3 }];
  const s = setup(() => [new Float32Array([1, 2]), new Float32Array([3])], async (text, pcm) => {
    assert.equal(text, 'Hi'); assert.deepEqual([...pcm], [1, 2, 3]); return ranges;
  });
  await s.run([{ chapter: 0, start: 0, text: 'Hi' }]);
  assert.deepEqual(s.output.map(item => item.pcm), [[1, 2, 3]]);
  assert.equal(s.output[0].ranges, ranges);
  assert.equal(s.output[0].first, true);
  assert.deepEqual(s.warnings, []);
});

test('alignment failure preserves PCM and never invents word timings', async () => {
  const s = setup(() => [new Float32Array([1, 2])], async () => { throw new Error('unsupported transcript'); });
  await s.run([{ chapter: 0, start: 0, text: '12' }]);
  assert.deepEqual(s.output[0].pcm, [1, 2]);
  assert.equal(s.output[0].ranges, null);
  assert.match(s.warnings[0], /unavailable/);
});

test('a future sentence failure stays with its own queued PCM and later success clears it', async () => {
  const s = setup(() => [new Float32Array([1, 2])], async text => {
    if (text === 'bad') throw new Error('unsupported transcript');
    return [{ sourceStart: 0, sourceEnd: 2, startFrame: 0, endFrame: 1 }];
  });
  await s.run([{ text: 'good' }, { text: 'bad' }, { text: 'good again' }]);
  assert.deepEqual(s.output.map(item => item.warning), [null, 'Word highlighting unavailable: unsupported transcript', null]);
  assert.deepEqual(s.output.map(item => item.segment.text), ['good', 'bad', 'good again']);
});

test('oversize sentence switches to streaming without losing or duplicating frames', async () => {
  const a = new Float32Array(24000 * 20).fill(1), b = new Float32Array([2, 3]);
  const s = setup(() => [a, b], async () => { throw new Error('should not align'); });
  await s.run([{ chapter: 0, start: 0, text: 'long' }]);
  assert.deepEqual(s.output.map(item => item.pcm.length), [a.length, b.length]);
  assert.equal(s.output[0].pcm[0], 1);
  assert.deepEqual(s.output[1].pcm, [2, 3]);
  assert.deepEqual(s.output.map(item => item.first), [true, false]);
  assert.match(s.warnings[0], /longer than 20 seconds/);
});

test('empty leading PCM does not consume the first-audio marker', async () => {
  const s = setup(() => [new Float32Array(), new Float32Array([2])], async () => []);
  await s.run([{ chapter: 0, start: 1, text: 'Hi' }]);
  assert.deepEqual(s.output.map(item => [item.first, item.pcm]), [[true, [2]]]);
});

test('a nonempty sentence that produces no audio fails visibly', async () => {
  const s = setup(() => [new Float32Array()], async () => []);
  await assert.rejects(s.run([{ chapter: 0, start: 1, text: 'Hi' }]), /produced no audio/);
  assert.deepEqual(s.output, []);
});

test('a single unexpectedly oversized backend chunk is scheduled in bounded pieces', async () => {
  const pcm = new Float32Array(24000 * 20 + 2);
  pcm[0] = 1; pcm[pcm.length - 1] = 2;
  const s = setup(() => [pcm], async () => { throw new Error('should not align'); });
  await s.run([{ chapter: 0, start: 0, text: 'long' }]);
  assert.deepEqual(s.output.map(item => item.pcm.length), [24000 * 20, 2]);
  assert.deepEqual(s.output.map(item => item.first), [true, false]);
  assert.equal(s.output[0].pcm[0], 1);
  assert.equal(s.output[1].pcm[1], 2);
});

test('cancellation while alignment waits emits no stale audio or later sentence', async () => {
  let release, entered;
  const ready = new Promise(resolve => { entered = resolve; });
  const s = setup(() => [new Float32Array([1])], async () => {
    entered(); return await new Promise(resolve => { release = resolve; });
  });
  const running = s.run([{ text: 'first' }, { text: 'second' }]);
  await ready;
  s.stop();
  release([]);
  await running;
  assert.deepEqual(s.output, []);
  assert.deepEqual(s.requests, ['first']);
});

test('partial PCM is handed to playback before a synthesis failure', async () => {
  const abort = new AbortController(), output = [];
  const model = { sampleRate: 24000, stream() { return { async *[Symbol.asyncIterator]() {
    yield new Float32Array([1, 2]); throw new Error('synthesis failed');
  } }; } };
  await assert.rejects(playAlignedSegments({ segments: [{ text: 'hello' }], model, signal: abort.signal,
    isCurrent: () => true, getAligner: async () => { throw new Error('unused'); }, setStream() {},
    enqueue: async (_index, _segment, pcm, ranges, first, warning) => output.push({ pcm: [...pcm], ranges, first, warning }),
    warn() {} }), /synthesis failed/);
  assert.deepEqual(output, [{ pcm: [1, 2], ranges: null, first: true, warning: 'Word highlighting unavailable for incomplete speech.' }]);
});

test('aligned streaming schedules later chunks without joining or rejecting a long sentence', async () => {
  const controller = new AbortController(), output = [];
  const model = { sampleRate: 24000, streamAligned() { return { async *[Symbol.asyncIterator]() {
    yield { pcm: new Float32Array(300000), timing: { ranges: [{ sourceStart: 0, sourceEnd: 5, startFrame: 0, endFrame: 300000 }], warning: null } };
    yield { pcm: new Float32Array(300000), timing: { ranges: [{ sourceStart: 6, sourceEnd: 11, startFrame: 0, endFrame: 300000 }], warning: null } };
  } }; } };
  await playAlignedSegments({ segments: [{ text: 'hello world' }], model, signal: controller.signal,
    isCurrent: () => true, getAligner: async () => { throw new Error('unused'); }, setStream() {},
    enqueue: async (_i, _s, pcm, ranges, first) => output.push({ length: pcm.length, ranges, first }) });
  assert.deepEqual(output.map(o => o.length), [300000, 300000]);
  assert.deepEqual(output.map(o => o.first), [true, false]);
  assert.deepEqual(output.map(o => o.ranges[0].sourceStart), [0, 6]);
});

test('aligned streaming preserves delivered chunks when later synthesis fails', async () => {
  const controller = new AbortController(), output = [], completed = [];
  const model = { sampleRate: 24000, streamAligned() { return { async *[Symbol.asyncIterator]() {
    yield { pcm: new Float32Array([0.25]), timing: null };
    throw new Error('later chunk failed');
  } }; } };
  await assert.rejects(playAlignedSegments({ segments: [{ text: 'hello' }], model, signal: controller.signal,
    isCurrent: () => true, getAligner: async () => { throw new Error('unused'); }, setStream() {},
    enqueue: async (_i, _s, pcm) => output.push([...pcm]), afterSegment: segment => completed.push(segment) }), /Speech stopped before the sentence finished: later chunk failed/);
  assert.deepEqual(output, [[0.25]]);
  assert.deepEqual(completed, []);
});

test('stream preparation remains active until the last aligned chunk is consumed', async () => {
  const controller = new AbortController(), events = [];
  let release, entered;
  const waiting = new Promise(resolve => { entered = resolve; });
  const gate = new Promise(resolve => { release = resolve; });
  const model = { sampleRate: 24000, streamAligned() { return { async *[Symbol.asyncIterator]() {
    yield { pcm: new Float32Array([0.25]), timing: null };
    entered(); await gate;
    yield { pcm: new Float32Array([0.5]), timing: null };
  } }; } };
  const running = playAlignedSegments({ segments: [{ text: 'hello' }], model, signal: controller.signal,
    isCurrent: () => true, getAligner: async () => { throw new Error('unused'); }, setStream() {},
    beforeSegment: () => { events.push('preparing'); return true; },
    enqueue: async () => { events.push('queued'); }, afterSegment: () => events.push('prepared') });
  await waiting;
  assert.deepEqual(events, ['preparing', 'queued']);
  release(); await running;
  assert.deepEqual(events, ['preparing', 'queued', 'queued', 'prepared']);
});

test('UTF-8 byte ranges preserve Unicode and reject split graphemes', () => {
  assert.deepEqual(utf8RangeToUtf16('Café 😀 world', 0, 5), [0, 4]);
  assert.deepEqual(utf8RangeToUtf16('Café 😀 world', 6, 10), [5, 7]);
  assert.equal(utf8RangeToUtf16('Café', 3, 4), null); // splits é byte sequence
  assert.equal(utf8RangeToUtf16('e\u0301 test', 0, 1), null); // splits one grapheme
});

test('reuses only the current bounded sentence and releases it when playback stops', () => {
  const descriptor = Object.getOwnPropertyDescriptor(Intl, 'Segmenter');
  const Original = Intl.Segmenter;
  let calls = 0;
  class CountingSegmenter extends Original {
    constructor(...args) { super(...args); calls++; }
  }
  try {
    Object.defineProperty(Intl, 'Segmenter', { configurable: true, value: CountingSegmenter });
    assert.deepEqual(utf8RangeToUtf16('café hello', 0, 5), [0, 4]);
    assert.deepEqual(utf8RangeToUtf16('café hello', 6, 11), [5, 10]);
    assert.equal(calls, 1);
    assert.deepEqual(utf8RangeToUtf16('new sentence', 0, 3), [0, 3]);
    assert.equal(calls, 2);
    setSpokenWord(null, '', null);
    assert.deepEqual(utf8RangeToUtf16('new sentence', 0, 3), [0, 3]);
    assert.equal(calls, 3);
    // Above the cache limit the original conversion remains available.
    const long = 'a'.repeat(65_537);
    assert.deepEqual(utf8RangeToUtf16(long, 0, 1), [0, 1]);
    assert.deepEqual(utf8RangeToUtf16(long, 1, 2), [1, 2]);
    assert.equal(calls, 5);
  } finally {
    if (descriptor) Object.defineProperty(Intl, 'Segmenter', descriptor);
    else delete Intl.Segmenter;
  }
});

test('cached UTF-8 boundaries reject partial emoji and preserve replacement of lone surrogates', () => {
  assert.equal(utf8RangeToUtf16('🇨🇦 flag', 0, 4), null);
  assert.deepEqual(utf8RangeToUtf16('🇨🇦 flag', 0, 8), [0, 4]);
  assert.equal(utf8RangeToUtf16('👩🏽‍🚀', 0, 4), null);
  assert.deepEqual(utf8RangeToUtf16('\ud800x', 0, 3), [0, 1]);
  assert.equal(utf8RangeToUtf16('\ud800x', 1, 3), null);
});

test('oversized multibyte sentences use the uncached path without encoding twice', () => {
  const descriptor = Object.getOwnPropertyDescriptor(Intl, 'Segmenter');
  const OriginalEncoder = globalThis.TextEncoder;
  let encodes = 0;
  class CountingEncoder extends OriginalEncoder {
    encode(...args) { encodes++; return super.encode(...args); }
  }
  try {
    Object.defineProperty(Intl, 'Segmenter', { configurable: true, value: undefined });
    globalThis.TextEncoder = CountingEncoder;
    assert.equal(utf8RangeToUtf16('é'.repeat(32_769), 0, 2), null);
    assert.equal(encodes, 1);
  } finally {
    globalThis.TextEncoder = OriginalEncoder;
    if (descriptor) Object.defineProperty(Intl, 'Segmenter', descriptor);
    else delete Intl.Segmenter;
  }
});

test('without Intl.Segmenter ASCII ranges cannot split a CRLF grapheme', () => {
  const descriptor = Object.getOwnPropertyDescriptor(Intl, 'Segmenter');
  try {
    Object.defineProperty(Intl, 'Segmenter', { configurable: true, value: undefined });
    assert.deepEqual(utf8RangeToUtf16('a\r\nb', 0, 1), [0, 1]);
    assert.deepEqual(utf8RangeToUtf16('a\r\nb', 1, 3), [1, 3]);
    assert.equal(utf8RangeToUtf16('a\r\nb', 1, 2), null);
    assert.equal(utf8RangeToUtf16('a\r\nb', 2, 4), null);
    assert.equal(utf8RangeToUtf16('café', 0, 3), null);
  } finally {
    if (descriptor) Object.defineProperty(Intl, 'Segmenter', descriptor);
    else delete Intl.Segmenter;
  }
});

test('a late clear from an earlier sentence cannot target the current sentence', () => {
  assert.equal(isVisibleSegment({ chapter: 3, start: 4 }, 3, 5), false);
  assert.equal(isVisibleSegment({ chapter: 2, start: 5 }, 3, 5), false);
  assert.equal(isVisibleSegment({ chapter: 3, start: 5 }, 3, 5), true);
});
