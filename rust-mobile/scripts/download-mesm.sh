#!/usr/bin/env bash
set -euo pipefail
# Download the pinned mesm-tts voices: Heart v4 and nine ONNX voices.
# Usage: download-mesm.sh [OUTPUT_DIR]
# Apache-2.0: https://huggingface.co/mesmertech/mesm-tts
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-"$root/assets/android/models/mesm-tts"}
revision=40a3b2aa25ac9f1eea64b7ecb1da39891590820e
base="https://huggingface.co/mesmertech/mesm-tts/resolve/$revision"
mkdir -p "$out"
fetch() {
  [[ -f "$out/$2" ]] && return
  curl -fsSL --retry 3 -o "$out/$2.part" "$base/$1"
  mv "$out/$2.part" "$out/$2"
}
for file in config.json LICENSE NOTICE; do fetch "$file" "$file"; done
fetch web/v3/models/v4.pdn heart-v4.pdn
for voice in wren everly hadley miles trevor bryony maeve edwin hugh; do
  fetch "onnx/voices/$voice.onnx" "$voice.onnx"
done
(cd "$out" && sha256sum --check <<'SUMS'
71b96af95a78f3519e99501a936985bcd3804fd99a464316aceaf1378929f6b9  config.json
c37f44845a56fc5a2e5069b430afac4dd7fa8634dd94a6e701152f34f010c001  heart-v4.pdn
3b9485e8d546b437ede4c1b31d04879d0378e2167585647775e146ebf0522e93  wren.onnx
5f3240766efd56333f4be0c3a52bddc8e9c3438d37707abf96ed5c8e770875ca  everly.onnx
045069a58980ad74e141f6f61eb2a0611841dbba5a45a1fa7aac8eed17a4b2dc  hadley.onnx
ef9d59b43885b8806b100773fae52c086abc2d5afb59c4fcf3e93644856f22b6  miles.onnx
ff8f8fba5fc1f2436e37d54c3cc7fe40499d35c5e3373dfe55e25168573cba1f  trevor.onnx
80c0f9e939e64220806622bf9c86d35330fde1dd72bbdb8e535094d94f57d1ab  bryony.onnx
c690e522715d142f37f99bec07e1dbe8b7a2f2197b15a55514ee66910f2eeeb1  maeve.onnx
4a6953592d78f0b23dda16c96a7f343d919bfc6cf84baa1cccf661b9bf25e234  edwin.onnx
36db3b18dcdfe1e5bf7e0bd4828a0d2e7cd80556e2b8cdd03ca3026434457232  hugh.onnx
SUMS
)
