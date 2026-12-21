// Loads the current application's searchIndex.ts, transpiled without changes.
const fs = require('node:fs');
const vm = require('node:vm');
const ts = require('typescript');
const { performance } = require('node:perf_hooks');
const count = Number(process.argv[2] || 30000);
if (!Number.isSafeInteger(count) || count < 1 || count > 1000000) throw Error('count out of range');
if (!global.gc) throw Error('Run with node --expose-gc');
const source = fs.readFileSync('src/lib/epub/searchIndex.ts', 'utf8');
const output = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText;
const mod = { exports: {} };
vm.runInNewContext(output, { exports: mod.exports, module: mod, require: (name) => {
  if (name === './pagination') return { getPageForSentence: () => { throw Error('pagination not expected'); } };
  throw Error(`unexpected import ${name}`);
} });
const sentences = Array.from({length: count}, (_, index) => ({ id: `s${index}`,
  text: `Sentence ${index} contains ordinary words and repeated prose.${index + 1 === count ? ' needle' : ''}` }));
const book = { chapters: [{ title: 'Synthetic', sentences }] };
global.gc();
const before = process.memoryUsage();
const queries = {};
for (const query of ['absentword', 'needle', 'ordinary']) {
  const runs = [];
  let matches;
  for (let i = 0; i < 20; i++) {
    const now = performance.now();
    matches = mod.exports.searchBook(book, query, null, 50).length;
    runs.push(performance.now() - now);
  }
  queries[query] = { runs_ms: runs, matches };
}
global.gc();
const after = process.memoryUsage();
console.log(JSON.stringify({ kind: 'current-web-search-node', synthetic_sentences: count,
  source: 'current searchIndex.ts via TypeScript transpile, synthetic corpus',
  rss_before_kib: Math.round(before.rss / 1024), rss_after_queries_kib: Math.round(after.rss / 1024),
  heap_before_bytes: before.heapUsed, heap_after_queries_bytes: after.heapUsed, queries }));
