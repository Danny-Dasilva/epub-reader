// Same-process parser-only comparison. This bundles the current app's actual
// TypeScript parser for a browser; it does not reproduce its Next.js UI/build.
import { chromium } from '@playwright/test';
import { createRequire } from 'node:module';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';

const repo = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const fixture = resolve(process.argv[2] ?? join(repo, 'e2e/fixtures/sample.epub'));
const count = Number(process.argv[3] ?? 5);
if (!Number.isInteger(count) || count < 1 || count > 50) throw new Error('Trial count must be 1–50');
const require = createRequire(import.meta.url);
const webpack = require('next/dist/compiled/webpack/webpack').webpack;
const scratch = await mkdtemp(join(tmpdir(), 'narrator-parser-compare-'));
const digest = value => createHash('sha256').update(value).digest('hex');
const sourcePaths = (await readdir(join(repo, 'src/lib/epub'))).filter(name => name.endsWith('.ts'))
  .sort().map(name => join(repo, 'src/lib/epub', name));
sourcePaths.push(join(repo, 'src/lib/tts/textPreprocessor.ts'));
sourcePaths.push(join(repo, 'rust-mobile/benchmarks/browser-parser-entry.ts'));
sourcePaths.push(join(repo, 'rust-mobile/benchmarks/browser-parser-ts-loader.cjs'));
const sourceHash = async () => {
  const hash = createHash('sha256');
  for (const path of sourcePaths) { hash.update(path.slice(repo.length)); hash.update(await readFile(path)); }
  return hash.digest('hex');
};
let browser;
try {
  const sourceBefore = await sourceHash();
  const entry = join(repo, 'rust-mobile/benchmarks/browser-parser-entry.ts');
  const loader = join(repo, 'rust-mobile/benchmarks/browser-parser-ts-loader.cjs');
  const config = { mode: 'production', context: repo, target: 'web', entry, devtool: false, optimization: { minimize: false },
    output: { path: scratch, filename: 'current-parser.js' },
    resolve: { extensions: ['.ts', '.js'], modules: [join(repo, 'node_modules'), 'node_modules'] },
    module: { rules: [{ test: /\.ts$/, use: loader }] }, performance: { hints: false } };
  await new Promise((done, fail) => webpack(config, (error, stats) => {
    if (error) return fail(error);
    if (stats.hasErrors()) return fail(new Error(stats.toString({ all: false, errors: true })));
    done();
  }));
  const bytes = await readFile(fixture);
  const bundle = await readFile(join(scratch, 'current-parser.js'));
  // Permit a frozen, independently built WASM package without replacing the
  // running web prototype's generated assets.
  const webRoot = resolve(process.env.BENCH_WEB_ROOT ?? join(repo, 'rust-mobile/apps/web'));
  const wasmGlue = await readFile(join(webRoot, 'pkg/reader_web.js'));
  const wasmBytes = await readFile(join(webRoot, 'pkg/reader_web_bg.wasm'));
  browser = await chromium.launch({ headless: true,
    ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}) });
  const page = await browser.newPage();
  await page.route('https://parser-bench.example/**', async route => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ status: 200, contentType: 'text/html', body: '<!doctype html><title>parser benchmark</title>' });
    if (path === '/current-parser.js') return route.fulfill({ status: 200, contentType: 'text/javascript', body: bundle });
    if (path === '/pkg/reader_web.js' || path === '/pkg/reader_web_bg.wasm') {
      return route.fulfill({ status: 200, contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript', body: path.endsWith('.wasm') ? wasmBytes : wasmGlue });
    }
    return route.fulfill({ status: 404 });
  });
  await page.goto('https://parser-bench.example/');
  await page.addScriptTag({ url: '/current-parser.js' });
  const observations = await page.evaluate(async ({ data, count, includeText }) => {
    const raw = Uint8Array.from(atob(data), ch => ch.charCodeAt(0));
    const wasm = await import('/pkg/reader_web.js');
    await wasm.default();
    const read = async name => {
      const input = raw.slice();
      const start = performance.now();
      let book;
      if (name === 'current') book = await window.currentParser(input.buffer);
      else {
        const handle = new wasm.WebBook(input);
        try { book = JSON.parse(handle.document_json()); } finally { handle.free(); }
      }
      const elapsedMs = performance.now() - start;
      const hash = async text => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))), n => n.toString(16).padStart(2, '0')).join('');
      const texts = book.chapters.map(ch => ch.plainText ?? ch.plain_text ?? '');
      const sentences = book.chapters.flatMap(ch => ch.sentences.map(sentence => sentence.text));
      // Rust ranges use UTF-8 bytes; the browser parser uses UTF-16 code units.
      // Normalize each range against its own sentence before comparing it.
      // This work is intentionally outside the measured parser interval.
      const decoder = new TextDecoder('utf-8', { fatal: true });
      const encoder = new TextEncoder();
      const formats = book.chapters.map(ch => ch.sentences.map(sentence => {
        const bytes = name === 'rustWasm' ? encoder.encode(sentence.text) : null;
        const offset = n => {
          if (!Number.isInteger(n) || n < 0 || (bytes ? n > bytes.length : n > sentence.text.length)) throw Error('Invalid formatting offset');
          return bytes ? decoder.decode(bytes.slice(0, n)).length : n;
        };
        return (sentence.formatting ?? []).map(span => [span.type, offset(span.startIndex), offset(span.endIndex)]);
      }));
      const blocks = book.chapters.map(ch => ch.sentences.map(sentence => [sentence.blockType ?? null,
        sentence.blockLevel ?? null, sentence.isBlockStart ?? false, sentence.isBlockEnd ?? false]));
      // Compare image payload strings and reading positions, not just image
      // counts. These fields are outside the timed region. Exact data-URL
      // equality is deliberately stricter than decoded-pixel equivalence.
      const images = book.chapters.map(ch => (ch.images ?? []).map(image =>
        [image.src ?? null, image.alt ?? null, image.sentenceIndex ?? null]));
      const tocItem = item => [item.href ?? null, item.label ?? null,
        (item.subitems ?? []).map(tocItem)];
      const chapterMetadata = book.chapters.map(ch => [ch.id ?? null, ch.href ?? null, ch.title ?? null]);
      return { parser: name, elapsedMs, chapters: book.chapters.length,
        sentences: sentences.length, images: book.chapters.reduce((sum, ch) => sum + (ch.images?.length ?? 0), 0),
        textChars: texts.reduce((sum, text) => sum + text.length, 0),
        textSha256: await hash(JSON.stringify(texts)), sentenceSha256: await hash(JSON.stringify(sentences)),
        formattingSha256: await hash(JSON.stringify(formats)), blockSha256: await hash(JSON.stringify(blocks)),
        imageFieldsSha256: await hash(JSON.stringify(images)),
        bookMetadataSha256: await hash(JSON.stringify([book.title ?? null, book.author ?? null, book.cover ?? null])),
        chapterMetadataSha256: await hash(JSON.stringify(chapterMetadata)),
        tocFieldsSha256: await hash(JSON.stringify((book.toc ?? []).map(tocItem))),
        ...(includeText ? { texts, sentenceTexts: sentences } : {}) };
    };
    await read('current'); await read('rustWasm');
    const runs = [];
    for (let i = 0; i < count; i++) for (const name of i % 2 ? ['rustWasm', 'current'] : ['current', 'rustWasm']) runs.push(await read(name));
    return runs;
  }, { data: bytes.toString('base64'), count, includeText: process.env.BENCH_INCLUDE_TEXT === '1' });
  if (sourceBefore !== await sourceHash()) throw new Error('Current parser source changed during measurement');
  console.log(JSON.stringify({ fixture, fixtureSha256: digest(bytes), fixtureBytes: bytes.length,
    currentSourceSha256: sourceBefore, bundledCurrentParserSha256: digest(bundle), wasmSha256: digest(wasmBytes),
    browserVersion: browser.version(), observations,
    limitations: ['Browser parser-only comparison; excludes UI, IndexedDB and rendering.',
      'TypeScript parser bundled separately from the production Next.js build.',
      'Warm-up performed; cache, host load and thermal conditions are not controlled.',
      'Check output parity before interpreting timing; models and TTS are not measured.'] }, null, 2));
} finally {
  if (browser) await browser.close();
  await rm(scratch, { recursive: true, force: true });
}
