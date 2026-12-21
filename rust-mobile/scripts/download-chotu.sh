#!/usr/bin/env bash
set -euo pipefail
# Download the pinned Chotu-TTS v0.3 INT8 model and US English voice vectors.
# Usage: download-chotu.sh [OUTPUT_DIR]
# Apache-2.0: https://huggingface.co/KingNish/Chotu-TTS-v0.3
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${1:-"$root/assets/android/models/chotu-tts-v0.3"}
revision=cb381cebf3b28d32156789dd3f43fe87f6c2c764
base="https://huggingface.co/KingNish/Chotu-TTS-v0.3/resolve/$revision"
mkdir -p "$out/voices"
files=(chotu_tts_v0_3_int8_mm.onnx vocab.json config.json voices/af_heart.bin voices/af_bella.bin
  voices/af_nicole.bin voices/am_fenrir.bin voices/am_michael.bin voices/am_adam.bin)
for file in "${files[@]}"; do
  [[ -f "$out/$file" ]] || curl -fsSL --retry 3 -o "$out/$file.part" "$base/$file"
  [[ -f "$out/$file.part" ]] && mv "$out/$file.part" "$out/$file"
done
curl -fsSL --retry 3 -o "$out/LICENSE" https://raw.githubusercontent.com/KingNish24/chotu-tts/7ba7b4512fec888d749c9ede7eee6c674de6c4bb/LICENSE
(cd "$out" && sha256sum --check <<'SUMS'
77ce2894585d9bf7b53cf64314e48957fcd03536ef4614fd1fe9fb14c3f58874  chotu_tts_v0_3_int8_mm.onnx
5a648d3e7d4e2a961671c5e01b1a183341fd73859d160ad5b4d6efb9e4624835  vocab.json
65fc3a3e709f001ba06ee060f9511b924b7d94447f25ed726683cb654fb78093  config.json
6452ae6529f835d0331f427150f55c84f8e3f643959ae864bafb1134aeac33fb  voices/af_heart.bin
d9345e7ccf291d86bfcebed7d1dd451123e6acb72c7a6129fe6462517624009a  voices/af_bella.bin
f9ffe877a441a8d59dc2f4064085c426384f659281c2a2db7bfc6d9170b8e4f9  voices/af_nicole.bin
f6716398b1b00b1e66c16b42eee0f04ba1eb721db8cd8c4f8e338266b654708d  voices/am_fenrir.bin
c1a4ede452168785d34c320407cdc4ab71b7f958b8626a01e094dc90b07965b6  voices/am_michael.bin
f0c61ed8b50da5e1c90000ddf8b7919c3beca3c572cdfa0245617a7fa28d4183  voices/am_adam.bin
SUMS
)
