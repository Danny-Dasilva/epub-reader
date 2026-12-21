#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
shared=$(cd "$here/../../assets/android" && pwd)
source_dir="${PARADEE_MODEL_DIR:-"$shared/models/paradee-8m-v1.3"}"
out="${PARADEE_STAGE_DIR:-"$here/vendor/paradee-8m-v1.3"}"
[[ ! -e "$out" ]] || { printf 'Destination already exists: %s\n' "$out" >&2; exit 1; }
bash "$shared/download-paradee.sh" "$source_dir"
mkdir -p "$(dirname "$out")"
stage=$(mktemp -d "$(dirname "$out")/.paradee-stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cp "$source_dir"/{config.json,paradee_int8.onnx,us_gold.json,us_silver.json,g2p.onnx,LICENSE,LICENSE-misaki} "$stage/"
# Preserve gzip bytes on servers that transparently decode .gz resources.
cp "$source_dir/g2p.json.gz" "$stage/g2p.json.gz.bin"
(cd "$stage" && sha256sum config.json paradee_int8.onnx us_gold.json us_silver.json g2p.onnx g2p.json.gz.bin LICENSE LICENSE-misaki > SHA256SUMS)
mv -T -n "$stage" "$out"
[[ ! -e "$stage" ]] || { printf 'Destination appeared during staging\n' >&2; exit 1; }
trap - EXIT
printf 'Staged Paradee assets at %s\n' "$out"
