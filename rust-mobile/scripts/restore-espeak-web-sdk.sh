#!/usr/bin/env bash
set -euo pipefail

# Restore the locally pinned, extracted SDK without downloading packages.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
bundle="$root/rust-mobile/target-espeak-web-sdk"
manifest="$root/rust-mobile/benchmarks/results/leokani-espeak-wasm-2026-11-09/sdk-package-sha256.txt"
[[ ! -e "$bundle/sdk" ]] || { printf 'SDK already exists: %s\n' "$bundle/sdk" >&2; exit 1; }
(cd "$root" && sha256sum --check "$manifest")
temporary=$(mktemp -d "$bundle/.restore.XXXXXXXX")
trap 'rm -rf "$temporary"' EXIT
for package in "$bundle"/download/*.deb; do
  dpkg-deb -x "$package" "$temporary"
done
mv "$temporary" "$bundle/sdk"
trap - EXIT
printf 'Restored offline SDK in %s\n' "$bundle/sdk"
