// Exercise the production web parser, IndexedDB export, and Rust conversion.
import { chromium } from '@playwright/test';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
const source = await readFile(fileURLToPath(new URL('./export-web-library.js', import.meta.url)), 'utf8');
const browser = await chromium.launch({ headless: true, ...(process.env.BENCH_CHROMIUM_PATH ? { executablePath: process.env.BENCH_CHROMIUM_PATH } : {}), args: ['--no-sandbox'] });
const directory = await mkdtemp(join(tmpdir(), 'narrator-real-export-'));
try {
  const page = await browser.newPage();
  await page.goto(process.env.BENCH_URL || 'http://127.0.0.1:3417');
  await page.locator('input[type="file"]').setInputFiles('e2e/fixtures/sample-image.epub');
  await page.waitForURL(/\/reader\//, { timeout: 30_000 });
  const pending = page.waitForEvent('download');
  await page.evaluate(source);
  const output=join(directory,'library.json');
  await (await pending).saveAs(output);
  const native=spawnSync('cargo',['test','--manifest-path','rust-mobile/Cargo.toml','-p','reader-epub','--test','web_actual_e2e','--offline','--','--ignored'], { env:{...process.env,NARRATOR_EXPORT_TEST:output},encoding:'utf8' });
  if(native.status!==0) throw new Error(`Native conversion failed:\n${native.stdout}\n${native.stderr}`);
  console.log('Production web EPUB import → backup → Rust conversion: passed');
} finally {await browser.close();await rm(directory,{recursive:true,force:true});}
