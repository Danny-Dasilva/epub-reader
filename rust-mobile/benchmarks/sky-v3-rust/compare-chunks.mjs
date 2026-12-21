// Compare the isolated Rust splitter with the actual web frontend.
import { execFileSync } from 'node:child_process';
import { splitInflectText } from '../../../src/lib/tts/inflectFrontend.ts';

const binary = process.argv[2];
if (!binary || process.argv.length !== 3) throw new Error('usage: node compare-chunks.mjs RUST_PROBE');
const fixtures = [
  'The bright lighthouse shines. A gentle breeze crosses the harbor.',
  'Dr. Smith paid $12.50, then left!',
  'Hello!? What; next: yes.',
  '  Ａ\tquiet\nroom。  ',
  `${'word '.repeat(100)}ending.`,
  `${'a'.repeat(150)}, ${'b'.repeat(160)}`,
  `${'x'.repeat(300)} end`,
  `${'a'.repeat(100)} 😀 ${'b'.repeat(100)} 😀 ${'c'.repeat(100)}`,
];
for (const [index, text] of fixtures.entries()) {
  const expected = splitInflectText(text);
  const actual = JSON.parse(execFileSync(binary, ['.', '--chunks-only', text], { encoding: 'utf8' }));
  if (JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`fixture ${index} differs\nweb=${JSON.stringify(expected)}\nrust=${JSON.stringify(actual)}`);
  }
}
console.log(`${fixtures.length} chunk fixtures match`);
