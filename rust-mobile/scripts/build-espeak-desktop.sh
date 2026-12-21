#!/usr/bin/env bash
set -euo pipefail
# Build a Linux eSpeak bundle from the same revision as the Android frontend.
# eSpeak NG is GPL-3.0; observe its license and source-distribution requirements.
# Usage: build-espeak-desktop.sh SOURCE_CHECKOUT OUTPUT_BUNDLE
source_dir=${1:?path to eSpeak NG source checkout required}
out=${2:?output bundle path required}
expected=c644946a0f59c7d21a120d220aba475d6916e1f1
[[ $(uname -s) == Linux ]] || { printf 'This provisioning script currently supports Linux only.\n' >&2; exit 1; }
[[ $(git -C "$source_dir" rev-parse HEAD) == "$expected" ]] || { printf 'eSpeak source must be at revision %s\n' "$expected" >&2; exit 1; }
[[ -z $(git -C "$source_dir" status --porcelain --untracked-files=all) ]] || { printf 'eSpeak source checkout must be clean.\n' >&2; exit 1; }
[[ ! -e "$out" && ! -L "$out" ]] || { printf 'Output already exists: %s\n' "$out" >&2; exit 1; }
parent=$(dirname "$out")
[[ -d "$parent" ]] || { printf 'Output parent directory does not exist: %s\n' "$parent" >&2; exit 1; }
work=$(mktemp -d "$parent/.narrator-espeak.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
cmake -S "$source_dir" -B "$work/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DENABLE_TESTS=OFF -DUSE_LIBPCAUDIO=OFF -DUSE_LIBSONIC=OFF -DUSE_MBROLA=OFF -DUSE_ASYNC=OFF
cmake --build "$work/build" --target data --parallel "${BUILD_JOBS:-4}"
cmake --build "$work/build" --target espeak-ng --parallel "${BUILD_JOBS:-4}"
mkdir "$work/bundle"
cp -L "$work/build/src/libespeak-ng/libespeak-ng.so" "$work/bundle/libespeak-ng.so"
cp -a "$work/build/espeak-ng-data" "$work/bundle/espeak-ng-data"
cp "$source_dir/COPYING" "$source_dir/COPYING.APACHE" "$source_dir/COPYING.BSD2" "$source_dir/COPYING.UCD" "$work/bundle/"
printf '%s\n' "$expected" > "$work/bundle/ESPEAK_REVISION"
(cd "$work/bundle" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
[[ ! -e "$out" && ! -L "$out" ]] || { printf 'Output appeared during build: %s\n' "$out" >&2; exit 1; }
mv -T -n "$work/bundle" "$out"
[[ ! -d "$work/bundle" ]] || { printf 'Output appeared during build: %s\n' "$out" >&2; exit 1; }
printf 'Built eSpeak bundle: %s\n' "$out"
