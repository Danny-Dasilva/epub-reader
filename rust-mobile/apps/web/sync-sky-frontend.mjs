// Regenerate the browser-compatible frontend from the original reader source.
import { readFile, writeFile } from 'node:fs/promises';
import ts from 'typescript';
const source = await readFile(new URL('../../../src/lib/tts/inflectFrontend.ts', import.meta.url), 'utf8');
const emitted = ts.transpileModule(source, { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext } }).outputText
  .replace("from 'phonemizer'", "from './vendor/sky/phonemizer.js'");
await writeFile(new URL('./sky-frontend.js', import.meta.url),
  '// Derived from src/lib/tts/inflectFrontend.ts; keep behavior aligned.\n' + emitted);
