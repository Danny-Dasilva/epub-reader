#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
if [[ ! -d apps/web/vendor/sky ]]; then
  bash apps/web/stage-sky.sh
else
  (cd apps/web/vendor/sky && sha256sum -c --quiet SHA256SUMS)
fi
if [[ -d apps/web/vendor/paradee-8m-v1.3 ]]; then
  (cd apps/web/vendor/paradee-8m-v1.3 && sha256sum -c --quiet SHA256SUMS)
elif [[ -d assets/android/models/paradee-8m-v1.3 ]]; then
  bash apps/web/stage-paradee.sh
fi
cargo build --release -p reader-web --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir apps/web/pkg --out-name reader_web target/wasm32-unknown-unknown/release/reader_web.wasm
if [[ ! -f apps/web/node_modules/phonon-tts/index.js ]]; then
  printf '%s\n' 'Run npm ci in apps/web to install the pinned Phonon runtime.' >&2
  exit 1
fi
mkdir -p apps/web/vendor
rm -rf apps/web/vendor/phonon-tts
cp -R apps/web/node_modules/phonon-tts apps/web/vendor/phonon-tts
node apps/web/patch-phonon-backpressure.mjs apps/web/vendor/phonon-tts
