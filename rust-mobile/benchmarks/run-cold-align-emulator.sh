#!/usr/bin/env bash
# Experimental emulator comparison; does not clear app or emulator data.
set -euo pipefail
if [ "$#" -ne 4 ]; then
  printf 'usage: %s SERIAL SERIAL_APK OVERLAP_APK NEW_OUTPUT_DIR\n' "$0" >&2
  exit 2
fi
serial=$1
serial_apk=$(realpath "$2")
overlap_apk=$(realpath "$3")
output_dir=$4
mkdir "$output_dir"
output_dir=$(realpath "$output_dir")
repo_root=$(realpath "$(dirname "$0")/../..")
fixture="$repo_root/rust-mobile/benchmarks/fixtures/phonon-alphabetic.epub"
runner="$repo_root/rust-mobile/benchmarks/android-device.py"
sha256sum "$serial_apk" "$overlap_apk" "$fixture" "$runner" > "$output_dir/input-hashes-before.txt"
printf '%s\n' 'serial overlap overlap serial overlap serial' > "$output_dir/order.txt"
printf '%s\n' "${ADB_SERVER_PORT:-5037}" > "$output_dir/adb-server-port.txt"
for number in 1 2 3 4 5 6; do
  case "$number" in
    1|4|6) mode=serial; apk=$serial_apk ;;
    *) mode=overlap; apk=$overlap_apk ;;
  esac
  adb -s "$serial" install -r --abi arm64-v8a "$apk" > "$output_dir/$number-$mode-install.txt"
  if [ "$mode" = overlap ]; then
    python3 "$runner" --serial "$serial" --mode native --model phonon --trials 1 \
      --fixture "$fixture" --expect-cold-align-overlap > "$output_dir/$number-$mode.json"
  else
    python3 "$runner" --serial "$serial" --mode native --model phonon --trials 1 \
      --fixture "$fixture" > "$output_dir/$number-$mode.json"
  fi
done
sha256sum "$serial_apk" "$overlap_apk" "$fixture" "$runner" > "$output_dir/input-hashes-after.txt"
cmp "$output_dir/input-hashes-before.txt" "$output_dir/input-hashes-after.txt"
