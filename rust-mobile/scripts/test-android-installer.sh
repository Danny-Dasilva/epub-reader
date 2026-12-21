#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
sdk=${ANDROID_HOME:?Set ANDROID_HOME to Android SDK}
android_jar="$sdk/platforms/android-36/android.jar"
model="$root/models/leokani-tts-7m"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
javac -cp "$android_jar" -d "$tmp" "$root/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ModelInstaller.java" "$root/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ModelInstallSession.java" "$root/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ModelInstallProgress.java" "$root/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ModelDirectorySwap.java" "$root/apps/android/gradle/app/src/main/java/dev/gpui/mobile/SkyAssetInstaller.java" "$root/apps/android/tests/ModelInstallerGraphTest.java" "$root/apps/android/tests/ModelInstallerMigrationTest.java" "$root/apps/android/tests/ModelInstallerSessionBridgeTest.java" "$root/apps/android/gradle/app/src/test/java/dev/gpui/mobile/ModelDirectorySwapTest.java" "$root/apps/android/gradle/app/src/test/java/dev/gpui/mobile/ModelInstallSessionTest.java" "$root/apps/android/gradle/app/src/test/java/dev/gpui/mobile/ModelInstallProgressTest.java"
java -cp "$android_jar:$tmp" ModelInstallerGraphTest "$model/leokani-tts-int8.onnx" "$model/leokani-aligned.onnx" "$tmp"
java -cp "$android_jar:$tmp" ModelInstallerMigrationTest "$tmp"
java -cp "$android_jar:$tmp" dev.gpui.mobile.ModelDirectorySwapTest
java -cp "$android_jar:$tmp" dev.gpui.mobile.ModelInstallSessionTest
java -cp "$android_jar:$tmp" dev.gpui.mobile.ModelInstallProgressTest
java -cp "$android_jar:$tmp" ModelInstallerSessionBridgeTest
