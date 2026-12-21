#!/usr/bin/env bash
set -euo pipefail
: "${ANDROID_HOME:?Set ANDROID_HOME to an Android SDK with platform 36 and build-tools 36.0.0}"
destination=${1:?usage: build-follow-pause.sh /path/to/new-test.jar}
destination=$(realpath -m "$destination")
if [[ -e "$destination" ]]; then
  printf 'Refusing to replace existing file: %s\n' "$destination" >&2
  exit 1
fi
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
platform="$ANDROID_HOME/platforms/android-36"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/classes" "$work/dex"
javac -source 8 -target 8 \
  -cp "$platform/android.jar:$platform/uiautomator.jar:$platform/optional/android.test.base.jar" \
  -d "$work/classes" "$here/FollowResumeAfterPauseTest.java" \
  "$here/../results/emulator-timeline-a11y/RepetitiveTest.java"
"$ANDROID_HOME/build-tools/36.0.0/d8" --min-api 26 --lib "$platform/android.jar" \
  --output "$work/dex" "$work/classes/test/FollowResumeAfterPauseTest.class" \
  "$work/classes/test/FollowResumeAfterPauseTest\$Node.class" \
  "$work/classes/android/test/RepetitiveTest.class"
(cd "$work/dex" && zip -q "$destination" classes.dex)
printf 'Built %s\n' "$destination"
