import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, symlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { stageVerifiedAssets } from './stage-ctc.mjs';

test('staging is verified, idempotent and refuses conflicts', async () => {
  const dir = await mkdtemp(join(tmpdir(), 'ctc-stage-'));
  try {
    const source = join(dir, 'source'), target = join(dir, 'nested', 'model');
    await writeFile(source, 'verified bytes');
    const sha = createHash('sha256').update('verified bytes').digest('hex');
    const spec = [{ source, target, sha }];
    await stageVerifiedAssets(spec);
    await stageVerifiedAssets(spec);
    assert.equal(await readFile(target, 'utf8'), 'verified bytes');
    await writeFile(target, 'existing other data');
    await assert.rejects(stageVerifiedAssets(spec), /refusing to replace/);
    assert.equal(await readFile(target, 'utf8'), 'existing other data');
    await rm(target);
    await symlink(source, target);
    await assert.rejects(stageVerifiedAssets(spec), /refusing to replace/);
    await writeFile(source, 'bad source');
    await assert.rejects(stageVerifiedAssets(spec), /source checksum mismatch/);
  } finally { await rm(dir, { recursive: true, force: true }); }
});
