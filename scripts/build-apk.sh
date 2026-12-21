#!/usr/bin/env bash
# Compila el APK Android de Aeri (fork local) y, con --install, lo instala en el
# teléfono conectado por adb:  scripts/build-apk.sh [--install]
# Requiere: Rust + target aarch64-linux-android, Android SDK (platform 35,
# build-tools 35.0.0), NDK r27, JDK 21.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.0.12077973}"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
export LIBCLANG_PATH="${LIBCLANG_PATH:-/usr/lib}"
export AERI_KEYSTORE="${AERI_KEYSTORE:-$ROOT/android/keys/debug.jks}"
export JAVA_HOME="${JAVA_HOME:-$HOME/.local/opt/jdk21}"
export PATH="$JAVA_HOME/bin:$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin:$ANDROID_HOME/build-tools/35.0.0:$PATH"

rustup target add aarch64-linux-android >/dev/null 2>&1 || true

# Versión que el comprobador de actualizaciones compara con los releases de
# GitHub de Aeri (upstream). Mantener igual que la versión base que se hornea.
CARGO_VER="$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)"
export YTM_VERSION="${YTM_VERSION:-$CARGO_VER}"

( cd android/native && ./build.sh aarch64 )

APK="android/build/native/Aeri-Native.apk"
mkdir -p dist
OUT="dist/Aeri-android-${YTM_VERSION}.apk"
cp "$APK" "$OUT"
echo
echo "APK: $ROOT/$OUT"
echo "SHA-256: $(sha256sum "$OUT" | awk '{print $1}')"

if [[ "${1:-}" == "--install" ]]; then
  command -v adb >/dev/null || { echo "adb no está en PATH"; exit 1; }
  adb install -r "$OUT"
fi
