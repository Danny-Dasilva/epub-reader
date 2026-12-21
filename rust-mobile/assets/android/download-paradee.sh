#!/usr/bin/env bash
set -euo pipefail
# Apache-2.0 upstream model, Paradee G2P and Misaki English lexicons.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
dest=${1:-"$root/models/paradee-8m-v1.3"}
hf=https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3/resolve/b569f5efb789af5ba643a44af348427242ceb784
paradee=https://raw.githubusercontent.com/sahilmahendrakar/paradee/2de547e45da92840a636c499eb0782e988be1e47
misaki=https://raw.githubusercontent.com/hexgrad/misaki/fba1236595f2d2bf21d414ba6e57d25256afada3
mkdir -p "$dest"
fetch() {
  local url=$1 file=$2 hash=$3 temp
  if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$hash" "$dest/$file" | sha256sum -c --status; then return; fi
  temp=$(mktemp "$dest/.download.XXXXXX")
  if ! curl --fail --location --retry 3 "$url" -o "$temp" || ! printf '%s  %s\n' "$hash" "$temp" | sha256sum -c --status; then
    rm -f "$temp"
    printf 'Download or checksum failed: %s\n' "$file" >&2
    return 1
  fi
  mv -f "$temp" "$dest/$file"
}
fetch "$hf/onnx/paradee_int8.onnx" paradee_int8.onnx f68ed87562d040693dd0dd34e99c11b35ca24294e2149b840503bd1f25a2199f
fetch "$hf/config.json" config.json 021428dbdf35d2cc1d25f66e012ca2fef0439326eb3d60bea79955e223fdd713
fetch "$hf/tokenizer.json" tokenizer.json 77a02c8e164413299b4b4c403b14f8e0e1c1b727db4d46a09d6327b861060a34
fetch "$hf/LICENSE" LICENSE cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30
fetch "$paradee/paradee/data/g2p.onnx" g2p.onnx 121609f7860de960e329b882695b46b208232af0b05f8a00918dbd91bc3c5be8
fetch "$paradee/paradee/data/g2p.json.gz" g2p.json.gz 021865a4b25641c47f110eec78d8f2bcab30dd8e5ebe6ca363e96624327234a5
fetch "$misaki/misaki/data/us_gold.json" us_gold.json dc414872a49a28ae6c141463d502fd945f3b2fde040484fdc47d00cc4612686f
fetch "$misaki/misaki/data/us_silver.json" us_silver.json de8f67be911bb6c659187b4a65fd966b6a30e56350e0f790d763210b053ac475
fetch "$misaki/misaki/data/gb_gold.json" gb_gold.json 29e62f4b60261c88f7f3c2c7811ca3825978948090b72d2b27d565b729282f71
fetch "$misaki/misaki/data/gb_silver.json" gb_silver.json 48131e2d92ccc41655f4543e87e0f938e71463eb5a54be7f0693bb712ebb6bce
fetch "$misaki/LICENSE" LICENSE-misaki c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4
printf 'Paradee 8M v1.3 and English G2P assets verified at %s\n' "$dest"
