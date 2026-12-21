#!/usr/bin/env bash
set -euo pipefail
# Apache-2.0 release, including the publisher's pronunciation data and notices.
root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
dest=${1:-"$root/models/kale-tts-1-nano"}
release=https://huggingface.co/KaleComputer/kale-tts-1-nano/resolve/b6ce1887268c3667994fc3b0b2c82887c069915c
mkdir -p "$dest"
while read -r expected file; do
    if [[ -f "$dest/$file" ]] && printf '%s  %s\n' "$expected" "$dest/$file" | sha256sum -c --status; then
        continue
    fi
    mkdir -p "$(dirname "$dest/$file")"
    temporary=$(mktemp "$dest/.download.XXXXXX")
    if ! curl --fail --location --retry 3 "$release/$file" -o "$temporary" ||
        ! printf '%s  %s\n' "$expected" "$temporary" | sha256sum -c --status; then
        rm -f "$temporary"
        printf 'Kale download or checksum failed for %s\n' "$file" >&2
        exit 1
    fi
    mv -f "$temporary" "$dest/$file"
done < "$root/kale-nano.sha256"
printf 'Kale Nano and its ten speaker packs verified at %s\n' "$dest"
