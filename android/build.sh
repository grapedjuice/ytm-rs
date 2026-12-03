#!/usr/bin/env bash
# Build the APK: the Rust library for each ABI, then the Java side with Gradle.
#
#   android/build.sh [debug|release|both] [--install]
#
# debug: the emulator (x86_64) and the phone (arm64), quick Rust build.
#   Installed as `io.github.lukitazr.ytmrs.debug` ("ytm-rs Debug") so it can sit
#   side-by-side with release on the same device.
# release: optimized Rust (fat LTO, slow to build), for battery and speed on the phone,
#   with the dependencies that don't run every frame built for size (profile `android`).
#   Installed as `io.github.lukitazr.ytmrs` ("ytm-rs").
# both: build (and with --install, install) debug and release side-by-side.
# --install: adb install the APK(s) on the connected device or emulator.
# ABIS="arm64-v8a" builds only the phone's (default: arm64-v8a and x86_64 for debug,
# arm64-v8a alone for release: phones are arm64, x86_64 is the emulator).
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
[[ -f "$HOME/.local/opt/android-env.sh" ]] && source "$HOME/.local/opt/android-env.sh"

profile="${1:-debug}"
install=false
[[ "${2:-}" == "--install" || "${1:-}" == "--install" ]] && install=true
[[ "$profile" == "--install" ]] && profile=debug

case "$profile" in
    debug) profiles=(debug) ;;
    release) profiles=(release) ;;
    both) profiles=(debug release) ;;
    *) echo "usage: $0 [debug|release|both] [--install]" >&2; exit 2 ;;
esac

ndk_dir="${ANDROID_NDK_HOME:-}"
if [[ -z "$ndk_dir" && -n "${ANDROID_HOME:-}" && -d "$ANDROID_HOME/ndk" ]]; then
    ndk_dir="$(ls -1d "$ANDROID_HOME/ndk"/* 2>/dev/null | sort -V | tail -n1)"
fi
strip=""
if [[ -n "$ndk_dir" ]]; then
    strip="$(ls -1 "$ndk_dir"/toolchains/llvm/prebuilt/*/bin/llvm-strip 2>/dev/null | head -n1 || true)"
    # On Windows, cargo-ndk's CLANG_PATH lacks .exe, so bindgen's libclang.dll misses
    # Clang's resource include dir (stdbool.h). C_INCLUDE_PATH is preserved by cargo-ndk.
    clang_res="$(ls -1d "$ndk_dir"/toolchains/llvm/prebuilt/*/lib/clang/* 2>/dev/null | head -n1 || true)"
    if [[ -n "$clang_res" && -d "$clang_res/include" ]]; then
        command -v cygpath >/dev/null 2>&1 && clang_res="$(cygpath -m "$clang_res")"
        export C_INCLUDE_PATH="${C_INCLUDE_PATH:+$C_INCLUDE_PATH:}$clang_res/include"
    fi
fi

# Clean any legacy shared jniLibs so debug and release native libraries stay isolated.
rm -rf "$here/app/src/main/jniLibs"

build_variant() {
    local variant="$1"
    local cargo_flags=()
    # The `android` profile: `release`, with cold dependencies built for size (Cargo.toml).
    [[ "$variant" == release ]] && cargo_flags+=(--profile android)

    cd "$here/.."
    local version_name="" version_code=""
    if [[ -f "$here/version.properties" ]]; then
        version_name="$(grep -E '^versionName=' "$here/version.properties" | head -n1 | cut -d= -f2- | tr -d '\r')"
        version_code="$(grep -E '^versionCode=' "$here/version.properties" | head -n1 | cut -d= -f2- | tr -d '\r')"
    fi
    export YTM_ANDROID_COMMIT="${YTM_ANDROID_COMMIT:-$(git rev-parse HEAD 2>/dev/null || true)}"
    export YTM_ANDROID_BUILT_AT="${YTM_ANDROID_BUILT_AT:-$(date +%s)}"
    export YTM_ANDROID_VERSION_NAME="${YTM_ANDROID_VERSION_NAME:-$version_name}"
    export YTM_ANDROID_VERSION_CODE="${YTM_ANDROID_VERSION_CODE:-$version_code}"

    local targets=()
    local default_abis="arm64-v8a x86_64"
    [[ "$variant" == release ]] && default_abis="arm64-v8a"
    for abi in ${ABIS:-$default_abis}; do targets+=(-t "$abi"); done

    local jni_dir="$here/app/src/$variant/jniLibs"
    # Libraries from an earlier build for other ABIs would end up in the APK too.
    rm -rf "$jni_dir"
    cargo ndk "${targets[@]}" -P 33 -o "$jni_dir" build --lib "${cargo_flags[@]}"
    # Debug info would make the APK over a gigabyte; the symbols stay for readable crash logs.
    if [[ -n "$strip" && -x "$strip" ]]; then
        "$strip" --strip-debug "$jni_dir"/*/libytm_rs.so
    fi

    cd "$here"
    local apk="$here/app/build/outputs/apk/$variant/app-$variant.apk"
    # Packaged incrementally over an old APK, the file keeps the old libraries' size.
    rm -f "$apk"
    ./gradlew --quiet "assemble${variant^}"
    echo "APK ($variant): $apk ($(du -h "$apk" | cut -f1))"

    if $install; then
        adb install -r "$apk"
    fi
}

for variant in "${profiles[@]}"; do
    build_variant "$variant"
done
