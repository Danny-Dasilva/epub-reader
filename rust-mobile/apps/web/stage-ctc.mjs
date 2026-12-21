// Explicit local development staging; no downloads or overwrite of conflicts.
import { createHash, randomUUID } from 'node:crypto';
import { createReadStream, constants } from 'node:fs';
import { copyFile, link, lstat, mkdir, unlink } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

async function sha256(path) {
  const digest = createHash('sha256');
  for await (const chunk of createReadStream(path)) digest.update(chunk);
  return digest.digest('hex');
}

async function existing(path, expected) {
  let info;
  try { info = await lstat(path); }
  catch (error) { if (error.code === 'ENOENT') return false; throw error; }
  if (!info.isFile() || info.isSymbolicLink() || await sha256(path) !== expected)
    throw new Error(`refusing to replace conflicting asset: ${path}`);
  return true;
}

export async function stageVerifiedAssets(specs) {
  // Validate every source and existing destination before making any changes.
  for (const { source, target, sha } of specs) {
    const info = await lstat(source);
    if (!info.isFile() || info.isSymbolicLink() || await sha256(source) !== sha)
      throw new Error(`source checksum mismatch or not a regular file: ${source}`);
    await existing(target, sha);
  }
  for (const { source, target, sha } of specs) {
    if (await existing(target, sha)) continue;
    await mkdir(dirname(target), { recursive: true });
    const temporary = `${target}.tmp-${randomUUID()}`;
    try {
      await copyFile(source, temporary, constants.COPYFILE_EXCL);
      if (await sha256(temporary) !== sha) throw new Error(`copied asset checksum mismatch: ${target}`);
      try { await link(temporary, target); }
      catch (error) {
        if (error.code !== 'EEXIST' || !await existing(target, sha)) throw error;
      }
    } finally { await unlink(temporary).catch(error => { if (error.code !== 'ENOENT') throw error; }); }
  }
}

async function main() {
  const app = dirname(fileURLToPath(import.meta.url));
  const repo = resolve(app, '../../..');
  const dist = resolve(repo, 'node_modules/onnxruntime-web/dist');
  const files = [
    ['ort.min.mjs', '6dc76578151f32fab9e44896b189d68a34ce36092b41155f9f797478cebbc4b2'],
    ['ort-wasm-simd-threaded.jsep.mjs', 'c7b70c8003f077c62849e15275d0b1f1d1cf1a6dfc63b967400567c7224bfdbe'],
    ['ort-wasm-simd-threaded.jsep.wasm', 'ac0d8f1cfbf2732420ad78a86072b8507253c63885a61c3fd640b3055256d31d'],
  ].map(([name, sha]) => ({ source: resolve(dist, name), target: resolve(app, 'vendor/onnxruntime-web', name), sha }));
  files.push({ source: resolve(app, '../../models/wav2vec2-ctc/model_uint8.onnx'),
    target: resolve(app, 'assets/ctc/model_uint8.onnx'),
    sha: 'cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3' });
  await stageVerifiedAssets(files);
  console.log('Verified local CTC development assets are staged.');
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch(error => { console.error(`CTC staging failed: ${error.message}`); process.exitCode = 1; });
}
