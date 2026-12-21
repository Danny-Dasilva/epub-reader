#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

"${RUSTC:-rustc}" --edition=2021 --test \
    "$root/apps/android/tests/timeline_preparation_flow.rs" -o "$tmp/timeline-test"
"$tmp/timeline-test"
