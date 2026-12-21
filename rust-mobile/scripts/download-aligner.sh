#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="$root/models/wav2vec2-ctc"
revision=a19f851b3d42865797e410752b4c570c871e4825
base="https://huggingface.co/Xenova/wav2vec2-base-960h/resolve/$revision"
mkdir -p "$dest"
fetch() {
  local remote="$1" output="$2" hash="$3"
  if [[ -f "$dest/$output" ]] && printf '%s  %s\n' "$hash" "$dest/$output" | sha256sum -c --status; then return; fi
  local temp
  temp="$(mktemp "$dest/.download.XXXXXX")"
  if ! curl --fail --location --retry 3 "$base/$remote" -o "$temp" || ! printf '%s  %s\n' "$hash" "$temp" | sha256sum -c --status; then
    rm -f "$temp"
    printf 'Download or checksum failed for %s\n' "$remote" >&2
    return 1
  fi
  mv -f "$temp" "$dest/$output"
}
fetch onnx/model_uint8.onnx model_uint8.onnx cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3
fetch vocab.json vocab.json 4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5
printf 'Alignment model available in %s\n' "$dest"
