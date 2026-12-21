import test from 'node:test';
import assert from 'node:assert/strict';
import { formatRuns } from './format-runs.js';

function baseline(length, spans) {
  const boundaries = [...new Set([0, length, ...spans.flatMap(span => [span.startIndex, span.endIndex])])].sort((a,b) => a-b);
  return boundaries.slice(0,-1).map((start, i) => {
    const end = boundaries[i+1];
    const styles = spans.filter(style => style.startIndex <= start && style.endIndex >= end).map(style => style.type);
    return { start, end, bold: styles.includes('bold'), italic: styles.includes('italic'), underline: styles.includes('underline') };
  });
}
test('preserves nested, overlapping, unknown and coincident boundaries', () => {
  const spans = [
    {startIndex:0,endIndex:12,type:'bold'}, {startIndex:2,endIndex:9,type:'italic'},
    {startIndex:2,endIndex:9,type:'bold'}, {startIndex:4,endIndex:11,type:'underline'},
    {startIndex:5,endIndex:8,type:'unknown'}
  ];
  assert.deepEqual(formatRuns(12, spans), baseline(12, spans));
  assert.deepEqual(formatRuns(0, []), []);
  assert.deepEqual(formatRuns(5, []), baseline(5, []));
});
test('matches original algorithm across 3000 deterministic interval sets', () => {
  let state = 42; const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0);
  for (let trial=0; trial<3000; trial++) {
    const length=1+next()%100, n=next()%50, spans=[];
    for (let i=0;i<n;i++) {
      const startIndex=next()%length, endIndex=startIndex+1+next()%(length-startIndex);
      spans.push({startIndex,endIndex,type:['bold','italic','underline','unknown'][next()%4]});
    }
    assert.deepEqual(formatRuns(length,spans),baseline(length,spans));
  }
});
test('retains UTF-8 byte boundaries in combining, RTL and emoji text', () => {
  const text='cafe\u0301 שלום 👩‍🚀', encoder=new TextEncoder();
  const parts=['cafe\u0301',' שלום',' 👩‍🚀'];
  let offset=0; const spans=parts.map((part,i)=>{const startIndex=offset;offset+=encoder.encode(part).length;return {startIndex,endIndex:offset,type:['bold','italic','underline'][i]};});
  const bytes=encoder.encode(text); const decoder=new TextDecoder('utf-8',{fatal:true});
  const runs=formatRuns(bytes.length,spans);
  assert.deepEqual(runs,baseline(bytes.length,spans));
  assert.equal(runs.map(run=>decoder.decode(bytes.subarray(run.start,run.end))).join(''),text);
});
