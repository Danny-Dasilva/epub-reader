#!/usr/bin/env bash
set -euo pipefail
# Sky v3, the voice shared with the web reader. Apache-2.0.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
dest=${1:-"$root/public/models/inflect/sky-v3"}
base=https://huggingface.co/Danny-Dasilva/inflect-kokoro-voices/resolve/0803bd2c581a439755d54f6726e8d666f86f4ab0/sky-v3
mkdir -p "$dest/onnx"
while read -r hash file; do
  if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$hash" "$dest/$file" | sha256sum -c --status; then continue; fi
  curl --fail --silent --show-error --location --retry 3 "$base/$file" -o "$dest/$file.part"
  printf '%s  %s\n' "$hash" "$dest/$file.part" | sha256sum -c --status || { rm -f "$dest/$file.part"; printf 'Checksum failed: %s\n' "$file" >&2; exit 1; }
  mv -f "$dest/$file.part" "$dest/$file"
done <<'SUMS'
12c48c640d1d0baf158d45175a4238b9227c71c77f50b0d15791b8efc08cd793 LICENSE
2ead63b7d9cddd6c1d12a96d88de0ade6fd3eabd1278825c0a3a2c1d3647ab4b THIRD_PARTY_NOTICES.md
9a1a4c62016ba36d7952e1472da9c772055119d479ab1d25c6570271bf232eb3 config.json
c44719439ab2e6d9500efb46fc2674d9c1204116842f3606ece66db8f9634314 frontend.json
69d6d41a0b4e0392f897d3a186f3059f498c0ac16b9b411ec6fd428fc16e0de3 symbols.json
24a79171f37c63123de067b87eb223dcc0d79dfa9ece5a05f4fe43a2de023af7 onnx/duration.onnx
f812a3cc4af764a5c84dcc5660673bdbb5a0a8365e523466af67b2113c8c5526 onnx/decode.onnx
SUMS
printf 'Sky v3 verified at %s\n' "$dest"
