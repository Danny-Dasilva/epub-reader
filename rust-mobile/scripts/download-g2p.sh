#!/usr/bin/env bash
set -euo pipefail
# Upstream code MIT; model and lexicon CC BY 4.0. Credit Leokani G2P by
# Milliwatt Labs (milliwattlabs.com) and retain upstream NOTICE.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
dest=${1:-"$root/models/leokani-g2p"}
revision=df8bc119c0b45bc8bf885b1f5f8a6c19f3dee82c
base="https://raw.githubusercontent.com/Milliwatt-Labs/leokani-g2p/$revision/src/leokani_g2p"
mkdir -p "$dest"
fetch() {
  local file=$1 hash=$2 tmp
  if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$hash" "$dest/$file" | sha256sum -c --status; then return; fi
  tmp=$(mktemp "$dest/.download.XXXXXX")
  if ! curl --fail --location --retry 3 "$base/$file" -o "$tmp" || ! printf '%s  %s\n' "$hash" "$tmp" | sha256sum -c --status; then
    rm -f "$tmp"; printf 'G2P download or checksum failed: %s\n' "$file" >&2; return 1
  fi
  mv -f "$tmp" "$dest/$file"
}
fetch context.onnx b525b8e290004d33f5996c4954bcf289654806133b32289b7842c49da5ac1d20
fetch oov-encoder.onnx 4a91d053c5cba5b910bc8aa4c1301e2db4dd33f47b9e3841df9e4596efb7ef3a
fetch oov-decoder.onnx fe951d01dc9f2b8e1e3a6bba224ba74ea256713029c8512a02c4192ca503619e
fetch leokani-g2p.data b25d3baf82efc5da668b47bf34a86e7900378b2236d56bcf75cfd4a167d61a1b
fetch leokani-g2p-words.data fa88a96b7e42c61b8e7b9acaf9787e8537d3d1e8dd4e06764e05e75537fc2aa2
printf 'Leokani G2P context assets verified at %s (CC BY 4.0).\n' "$dest"
