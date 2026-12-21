// Node 24 type stripping lets this compare the original frontend directly.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import ts from 'typescript';
import * as original from '../../../src/lib/tts/inflectFrontend.ts';
import * as port from './sky-frontend.js';
const inventory = JSON.parse(await readFile(new URL('../../../public/models/inflect/sky-v3/symbols.json', import.meta.url), 'utf8'));
const source = await readFile(new URL('../../../src/lib/tts/inflectFrontend.ts', import.meta.url), 'utf8');
const emitted = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext } }).outputText
  .replace("from 'phonemizer'", "from './vendor/sky/phonemizer.js'");
assert.equal(await readFile(new URL('./sky-frontend.js', import.meta.url), 'utf8'),
  '// Derived from src/lib/tts/inflectFrontend.ts; keep behavior aligned.\n' + emitted);
for (const text of ['The ocean rolls gently.', 'Dr. Smith paid $1,234.50.', 'A café\nby the sea!', 'Wait: 3:30, really?']) {
  const originalPhones = await original.phonemizeInflectText(text);
  const portPhones = await port.phonemizeInflectText(text);
  assert.equal(portPhones, originalPhones);
  assert.deepEqual(port.phonemesToTokenIds(portPhones, inventory, true), original.phonemesToTokenIds(originalPhones, inventory, true));
  assert.deepEqual(port.splitInflectText(text), original.splitInflectText(text));
}
console.log('Sky frontend matches the original for four punctuation and Unicode fixtures');
