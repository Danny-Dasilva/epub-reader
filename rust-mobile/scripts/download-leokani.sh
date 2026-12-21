#!/usr/bin/env bash
set -euo pipefail
# Leokani model is CC BY-NC 4.0 (noncommercial only); see model card.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
revision=ba0beb24f7b124dc1eb297ffc28d01db892462bd
dest=${1:-"$root/models/leokani-tts-7m"}
base="https://huggingface.co/milliwattlabs/leokani-tts-7M/resolve/$revision"
mkdir -p "$dest"
fetch() {
  local file=$1 hash=$2 temp
  if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$hash" "$dest/$file" | sha256sum -c --status; then return; fi
  temp=$(mktemp "$dest/.download.XXXXXX")
  if ! curl --fail --location --retry 3 "$base/$file" -o "$temp" || ! printf '%s  %s\n' "$hash" "$temp" | sha256sum -c --status; then
    rm -f "$temp"
    printf 'Download or checksum failed: %s\n' "$file" >&2
    return 1
  fi
  mv -f "$temp" "$dest/$file"
}
fetch config.json 9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff
fetch leokani-tts-int8.onnx b68ebd5df4e2ac24ed8eddae9519db0b3766b1bf5999ddcff0779be036c14a54
printf 'Leokani 7M checkpoint verified at %s (CC BY-NC 4.0)\n' "$dest"
