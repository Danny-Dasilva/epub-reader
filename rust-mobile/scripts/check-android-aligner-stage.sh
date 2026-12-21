#!/usr/bin/env bash
# Check the actual staged bytes, not only a potentially stale local manifest.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
stage=${1:-"$root/assets/android"}
model="$stage/models/wav2vec2-ctc/model_int8.onnx"
expected=cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3
if [[ ! -f "$model" ]]; then
  printf 'Missing Android alignment model: %s\n' "$model" >&2
  exit 1
fi
actual=$(sha256sum "$model")
actual=${actual%% *}
if [[ "$actual" != "$expected" ]]; then
  printf 'Android alignment stage has unexpected bytes: %s\n' "$model" >&2
  printf 'Expected unsigned model %s; got %s. Re-provision before pushing.\n' "$expected" "$actual" >&2
  exit 1
fi
printf 'Android alignment stage matches the pinned unsigned model.\n'
