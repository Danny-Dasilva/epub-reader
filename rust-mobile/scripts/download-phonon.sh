#!/usr/bin/env bash
set -euo pipefail
# Phonon 31m English, Apache-2.0 model; verify separate voice terms.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dest=${1:-"$root/models/phonon-31m-en"}
revision=8c64b55ec301728e2d1695bfea87a08a267d0c2d
base="https://huggingface.co/gradium/phonon-31m-en/resolve/$revision"
mkdir -p "$dest"
fetch() {
  local file=$1 expected=$2 temp
  if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$expected" "$dest/$file" | sha256sum -c --status; then return; fi
  temp=$(mktemp "$dest/.download.XXXXXX")
  if ! curl --fail --location --retry 3 "$base/$file" --output "$temp" || ! printf '%s  %s\n' "$expected" "$temp" | sha256sum -c --status; then
    rm -f "$temp"
    printf 'Download or checksum failed: %s\n' "$file" >&2
    return 1
  fi
  mv -f "$temp" "$dest/$file"
}
fetch config.json 7062ea376e6b158543c8abec8e5af67df171c49ad70eb7e2a0fb25c16f265e06
fetch default-voice.safetensors f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18
fetch model.q8.gguf a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae
fetch tokenizer.json 691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936
printf 'Phonon 31m checkpoint verified at %s\n' "$dest"
