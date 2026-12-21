const ts = require('typescript');

// Match the browser parser's TypeScript semantics without changing the app.
module.exports = source => ts.transpileModule(source, {
  compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext, esModuleInterop: true },
}).outputText;
