#!/usr/bin/env python3
"""Drive a separately installed benchmark-short-stream debug APK.

This is an intrusive test: it force-stops the target app, opens a synthetic
book and uses the installed Leokani voice read-only. Back up the APK, reader
library and settings first, and restore the normal APK after running it.
"""
import argparse
import hashlib
import importlib.util
import io
import json
import pathlib
import subprocess
import sys
import uuid
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('narrator_bench', ROOT / 'rust-mobile/benchmarks/android-device.py')
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)


def fixture_bytes():
    source = ROOT / 'e2e/fixtures/sample-image.epub'
    output = io.BytesIO()
    with zipfile.ZipFile(source) as original, zipfile.ZipFile(output, 'w') as result:
        for info in original.infolist():
            data = original.read(info.filename)
            if info.filename == 'content.opf':
                data = data.replace(b'Inline Image Test Book', b'Narrator Synthetic Short Stream Probe')
            elif info.filename == 'chapter1.xhtml':
                data = (b'<html xmlns="http://www.w3.org/1999/xhtml"><body>'
                        b'<p>Synthetic short stream probe.</p></body></html>')
            result.writestr(info, data)
    return output.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--serial', required=True)
    parser.add_argument('--adb', required=True)
    parser.add_argument('--test-apk-sha256', required=True,
                        help='SHA-256 of the separately built and installed test APK')
    parser.add_argument('--timeout', type=int, default=90)
    o = parser.parse_args()
    if len(o.test_apk_sha256) != 64 or any(c not in '0123456789abcdef' for c in o.test_apk_sha256):
        parser.error('--test-apk-sha256 must be a lowercase SHA-256')
    o.model = 'leokani'
    o.activity = 'app.narrator.reader/dev.gpui.mobile.GpuiInputActivity'
    remote = bench.shell(o, 'pm', 'path', bench.NATIVE).strip().removeprefix('package:')
    if not remote.startswith('/data/app/') or '\n' in remote:
        raise RuntimeError('Could not identify a single installed APK')
    result = subprocess.run([o.adb, '-s', o.serial, 'exec-out', 'cat', remote], capture_output=True, check=True, timeout=30)
    actual_apk = hashlib.sha256(result.stdout).hexdigest()
    if actual_apk != o.test_apk_sha256:
        raise RuntimeError('Installed APK does not match the explicitly supplied test hash')
    fixture = fixture_bytes()
    digest = hashlib.sha256(fixture).hexdigest()
    run = str(uuid.uuid4())
    name = 'narrator-bench-' + uuid.uuid4().hex + '.epub'
    # Log identifiers before mutation so an interrupted device can be cleaned
    # up without touching earlier, unrelated benchmark fixtures.
    print(f'run_id={run} fixture=files/{name} fixture_sha256={digest}', file=sys.stderr, flush=True)
    exists = subprocess.run([o.adb, '-s', o.serial, 'shell', 'run-as', bench.NATIVE, 'test', '-e', 'files/' + name], capture_output=True, timeout=15)
    if exists.returncode == 0:
        raise RuntimeError('Generated fixture path already exists')
    stream = None
    created = False
    try:
        # The unique name is now ours even if writing fails partway through.
        created = True
        bench.push_private_fixture(o, name, fixture)
        stream = bench.Events(o)
        launch = bench.shell(o, 'am', 'start', '-S', '-W', '-n', o.activity, timeout=45)
        if 'Status: ok' not in launch:
            raise RuntimeError('Activity did not launch')
        capabilities = bench.wait_capabilities(o, stream)
        bench.broadcast(o, run, 'run', name, digest)
        names = ['import_start', 'reader_ready', 'model_load_start', 'model_ready',
                 'synthesis_start', 'first_pcm', 'synthesis_complete',
                 'first_output_write_start', 'output_underruns_before_drain',
                 'synthetic_short_drain_complete']
        events = stream.get(run, names, o.timeout)
        final = events['synthetic_short_drain_complete']
        if (final.get('submitted_frames') != 1000 or not final.get('started')
                or not final.get('drain_completed') or final.get('error') is not None):
            raise RuntimeError('Unexpected short-stream drain result: ' + repr(final))
        print(json.dumps({'test_apk_sha256': actual_apk, 'fixture_sha256': digest,
                          'run_id': run, 'capabilities': capabilities, 'events': events}, indent=2))
    finally:
        if stream:
            stream.close()
        for command in ([o.adb, '-s', o.serial, 'shell', 'am', 'force-stop', bench.NATIVE],
                        [o.adb, '-s', o.serial, 'shell', 'run-as', bench.NATIVE, 'rm', '-f', 'files/' + name] if created else None):
            if command:
                try:
                    subprocess.run(command, check=True, capture_output=True, timeout=15)
                except (OSError, subprocess.SubprocessError) as error:
                    print(f'Cleanup failed for {name}: {error}', file=sys.stderr, flush=True)


if __name__ == '__main__':
    main()
