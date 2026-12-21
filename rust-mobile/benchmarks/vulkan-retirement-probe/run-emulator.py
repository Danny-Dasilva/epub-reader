#!/usr/bin/env python3
"""Run the read-only Vulkan probe on one new, private Android emulator."""
import hashlib
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
SDK = Path('/home/danny/Documents/personal/assistant/apps/client/.android-sdk')
PROBE = Path('/tmp/narrator-vulkan-retirement-probe-arm64')
OUT = ROOT / 'rust-mobile/benchmarks/results/android-vulkan-retirement-probe-2026-11-09'
OUT.mkdir(parents=True, exist_ok=False)
TMP = Path(tempfile.mkdtemp(prefix='narrator-vulkan74-', dir='/tmp'))
ADB_PORT, EMU_PORT = 5419, 5850
SERIAL = f'127.0.0.1:{EMU_PORT + 1}'
ADB = SDK / 'platform-tools/adb'
env = os.environ.copy()
env.update({'ANDROID_HOME': str(SDK), 'ANDROID_ADB_SERVER_PORT': str(ADB_PORT),
            'ANDROID_AVD_HOME': str(TMP / 'avd'), 'ANDROID_USER_HOME': str(TMP / 'android'),
            'ANDROID_EMU_CRASH_REPORTING_DATABASE': str(TMP / 'crash.db')})
adb_started = False
emulator = None

def run(args, *, timeout=60, check=True, data=None):
    return subprocess.run([str(x) for x in args], env=env, timeout=timeout,
                          input=data, stdin=None if data is not None else subprocess.DEVNULL,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=check)

def adb(*args, timeout=60, check=True):
    return run([ADB, '-P', ADB_PORT, '-s', SERIAL, *args], timeout=timeout, check=check)

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def reserve(name, mib):
    p = TMP / name
    try:
        with p.open('wb') as f:
            block = bytes(1024 * 1024)
            for _ in range(mib): f.write(block)
            f.flush()
            os.fsync(f.fileno())
    finally:
        p.unlink(missing_ok=True)

try:
    for port in (ADB_PORT, EMU_PORT, EMU_PORT + 1):
        with socket.socket() as sock: sock.bind(('127.0.0.1', port))
    (TMP / 'avd').mkdir()
    (TMP / 'android').mkdir()
    expected = sha(PROBE)
    (OUT / 'probe.sha256').write_text(f'{expected}  {PROBE}\n')
    reserve('preboot.bin', 1536)
    print('Real preboot allocation: 1.5 GiB', flush=True)
    run([SDK / 'cmdline-tools/latest/bin/avdmanager', 'create', 'avd', '-n', 'vulkan74',
         '-k', 'system-images;android-35;google_apis;x86_64', '-p', TMP / 'avd/vulkan74.avd'],
        timeout=120, data=b'no\n')
    run([ADB, '-P', ADB_PORT, 'start-server'])
    adb_started = True
    with (OUT / 'emulator.log').open('wb') as log:
        emulator = subprocess.Popen([str(SDK / 'emulator/emulator'), '-avd', 'vulkan74',
            '-port', str(EMU_PORT), '-no-window', '-no-audio', '-no-snapshot', '-no-boot-anim',
            '-gpu', 'swiftshader_indirect', '-memory', '2048', '-crash-report-mode', 'disabled'],
            env=env, stdout=log, stderr=log, start_new_session=True)
        deadline = time.monotonic() + 300
        while time.monotonic() < deadline:
            if emulator.poll() is not None: raise RuntimeError(f'emulator exited {emulator.returncode}')
            try:
                run([ADB, '-P', ADB_PORT, 'connect', SERIAL], timeout=5, check=False)
                result = adb('shell', 'getprop', 'sys.boot_completed', timeout=5, check=False)
                if result.returncode == 0 and result.stdout.strip() == b'1': break
            except subprocess.TimeoutExpired: pass
            time.sleep(2)
        else: raise RuntimeError('emulator did not complete boot before deadline')
        reserve('postboot.bin', 1024)
        print('Real postboot allocation: 1 GiB', flush=True)
        adb('push', PROBE, '/data/local/tmp/narrator-vulkan74', timeout=60)
        adb('shell', 'chmod', '700', '/data/local/tmp/narrator-vulkan74')
        guest = adb('shell', 'sha256sum', '/data/local/tmp/narrator-vulkan74').stdout.decode().split()[0]
        if guest != expected: raise RuntimeError('guest probe hash mismatch')
        (OUT / 'device.txt').write_bytes(adb('shell', 'getprop').stdout)
        result = adb('shell', '/data/local/tmp/narrator-vulkan74', timeout=60, check=False)
        (OUT / 'probe.stdout').write_bytes(result.stdout)
        (OUT / 'probe.stderr').write_bytes(result.stderr)
        (OUT / 'probe.exit').write_text(f'{result.returncode}\n')
        print(result.stdout.decode(errors='replace'), end='', flush=True)
        if result.returncode: raise RuntimeError('device probe returned nonzero')
except Exception as error:
    (OUT / 'failure.txt').write_text(f'{type(error).__name__}: {error}\n')
    raise
finally:
    if emulator is not None and emulator.poll() is None:
        try: adb('emu', 'kill', timeout=10, check=False)
        except (OSError, subprocess.TimeoutExpired): pass
        try: emulator.wait(timeout=15)
        except subprocess.TimeoutExpired:
            os.killpg(emulator.pid, signal.SIGTERM)
            try: emulator.wait(timeout=15)
            except subprocess.TimeoutExpired:
                os.killpg(emulator.pid, signal.SIGKILL)
                emulator.wait(timeout=15)
    if adb_started:
        try: run([ADB, '-P', ADB_PORT, 'kill-server'], timeout=10, check=False)
        except (OSError, subprocess.TimeoutExpired): pass
    shutil.rmtree(TMP)
