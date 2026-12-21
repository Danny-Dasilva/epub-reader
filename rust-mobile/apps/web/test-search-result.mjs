import { test } from 'node:test';
import assert from 'node:assert/strict';
import { searchExcerpt } from './search-result.js';

test('UTF-8 search ranges preserve emoji and combining graphemes', () => {
  const text = '🐈 cafe\u0301 and lighthouse';
  const bytes = new TextEncoder();
  const start = bytes.encode('🐈 ').length;
  const end = start + bytes.encode('cafe\u0301').length;
  assert.deepEqual(searchExcerpt(text, start, end, 3), { prefix: '🐈 ', match: 'cafe\u0301', suffix: ' an…' });
  assert.equal(searchExcerpt(text, start, end - 2).match, '', 'partial graphemes are not marked');
  assert.equal(searchExcerpt(text, 1, 2).match, '', 'invalid UTF-8 boundaries are not marked');
});

test('context clips on code point boundaries and source text is retained as text', () => {
  const text = '🐈🐈🐈match<script>🐈🐈🐈';
  const start = new TextEncoder().encode('🐈🐈🐈').length;
  const end = start + 5;
  assert.deepEqual(searchExcerpt(text, start, end, 2), { prefix: '…🐈🐈', match: 'match', suffix: '<s…' });
});
