#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
model=${1:?usage: test-desktop-smoke.sh PHONON_MODEL_DIR}
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-$root/rust-mobile/target}")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/bin"
cat > "$tmp/bin/pw-play" <<'PLAYER'
#!/bin/sh
cat > "$NARRATOR_SMOKE_CAPTURE"
PLAYER
chmod +x "$tmp/bin/pw-play"
CARGO_TARGET_DIR="$target_dir" CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}" cargo +1.97.1 build --offline --manifest-path "$root/rust-mobile/apps/desktop/Cargo.toml"
NARRATOR_SMOKE_CAPTURE="$tmp/capture.f32" PATH="$tmp/bin:$PATH" "$target_dir/debug/narrator-desktop" --smoke "$root/e2e/fixtures/sample.epub" "$model"
python3 - "$tmp/capture.f32" <<'PY'
import math,struct,sys
with open(sys.argv[1], 'rb') as f: data=f.read()
if len(data) % 4: raise SystemExit('partial float sample')
samples=[v[0] for v in struct.iter_unpack('<f',data)]
if not samples or not all(map(math.isfinite,samples)) or max(map(abs,samples)) <= 0.001: raise SystemExit('no valid non-silent PCM')
print(f'Captured {len(samples)} finite, non-silent PCM samples; physical playback not tested.')
PY
