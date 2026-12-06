#!/usr/bin/env bash
set -euo pipefail

work="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
sdk="${ANDROID_HOME:?Set ANDROID_HOME to your Android SDK}"
tools="$sdk/build-tools/35.0.1"
platform="$sdk/platforms/android-35/android.jar"
bin="${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}/toolchains/llvm/prebuilt/linux-x86_64/bin"
out="${1:-$work/target/ytm-rs-android.apk}"
out="$(realpath -m "$out")"
keystore="${ANDROID_KEYSTORE:?Set ANDROID_KEYSTORE to the app signing keystore}"
alias="${ANDROID_KEY_ALIAS:-androiddebugkey}"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

cd "$work"
case "${YTM_ANDROID_ARCH:-multi}" in
arm32)
    rust_targets=(armv7-linux-androideabi)
    abi_mappings=("armeabi-v7a:armv7-linux-androideabi:arm-linux-androideabi")
    arm32_linker="$bin/armv7a-linux-androideabi26-clang"
    export CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="$arm32_linker"
    export CC_armv7_linux_androideabi="$arm32_linker"
    export CXX_armv7_linux_androideabi="$bin/armv7a-linux-androideabi26-clang++"
    export AR_armv7_linux_androideabi="$bin/llvm-ar"
    ;;
multi)
    rust_targets=(aarch64-linux-android x86_64-linux-android)
    abi_mappings=("arm64-v8a:aarch64-linux-android:aarch64-linux-android" "x86_64:x86_64-linux-android:x86_64-linux-android")
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$bin/aarch64-linux-android26-clang"
    export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$bin/x86_64-linux-android26-clang"
    export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
    export CC_x86_64_linux_android="$CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER"
    export CXX_aarch64_linux_android="$bin/aarch64-linux-android26-clang++"
    export CXX_x86_64_linux_android="$bin/x86_64-linux-android26-clang++"
    export AR_aarch64_linux_android="$bin/llvm-ar" AR_x86_64_linux_android="$bin/llvm-ar"
    ;;
*) echo "Unsupported YTM_ANDROID_ARCH: ${YTM_ANDROID_ARCH}; expected multi or arm32" >&2; exit 2 ;;
esac
export LIBCLANG_PATH="$bin/../lib"
export BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$bin/../sysroot -resource-dir=$bin/../lib/clang/19"

if [[ "${YTM_SKIP_RUST_BUILD:-0}" != 1 ]]; then
    target_args=()
    for target in "${rust_targets[@]}"; do target_args+=(--target "$target"); done
    cargo build --locked --profile android --lib "${target_args[@]}"
fi
mkdir -p "$scratch/classes" "$scratch/dex" "$scratch/apk" "$(dirname "$out")"
for mapping in "${abi_mappings[@]}"; do
    IFS=: read -r abi _ _ <<< "$mapping"
    mkdir -p "$scratch/apk/lib/$abi"
done
sdk_jars=()
if [[ -n "${DISCORD_ANDROID_AAR:-}" ]]; then
    [[ "${YTM_ANDROID_ARCH:-multi}" != arm32 ]] || { echo "Discord presence is not available for the ARM32 Android build" >&2; exit 1; }
    discord_id="${DISCORD_APPLICATION_ID:?Set DISCORD_APPLICATION_ID to your public Discord Application ID}"
    [[ "$discord_id" =~ ^[1-9][0-9]{16,18}$ ]] || { echo "Invalid Discord Application ID" >&2; exit 1; }
    mkdir -p "$scratch/discord"
    unzip -q "$DISCORD_ANDROID_AAR" 'libs/*.jar' 'prefab/modules/discord_partner_sdk/include/*' \
        'jni/arm64-v8a/libdiscord_partner_sdk.so' 'jni/x86_64/libdiscord_partner_sdk.so' -d "$scratch/discord"
    sdk_jars=("$scratch/discord/libs/"*.jar)
    for mapping in "${abi_mappings[@]}"; do
        IFS=: read -r abi target triple <<< "$mapping"
        lib_dir="$scratch/apk/lib/$abi"
        "$bin/llvm-strip" --strip-unneeded -o "$lib_dir/libdiscord_partner_sdk.so" \
            "$scratch/discord/jni/$abi/libdiscord_partner_sdk.so"
        "$bin/${triple}26-clang++" -std=c++20 -O2 -shared -fPIC -fvisibility=hidden -static-libstdc++ \
            "-DYTM_DISCORD_APPLICATION_ID=${discord_id}ULL" \
            -I "$scratch/discord/prefab/modules/discord_partner_sdk/include" \
            "$work/android/discord-presence.cpp" -L "$lib_dir" -ldiscord_partner_sdk -llog \
            -Wl,--no-undefined -o "$lib_dir/libytm_discord.so"
    done
fi
"$tools/aapt2" compile --dir "$work/android/res" -o "$scratch/resources.zip"
link_args=()
# Our own application ID and version, without touching the Java package (org.ytmrs.android),
# so the JNI symbols in src/android stay valid.
if [[ -n "${YTM_APP_ID:-}" ]]; then link_args+=(--rename-manifest-package "$YTM_APP_ID" --custom-package org.ytmrs.android); fi
if [[ -n "${YTM_VERSION_CODE:-}" ]]; then link_args+=(--version-code "$YTM_VERSION_CODE" --replace-version); fi
if [[ -n "${YTM_VERSION_NAME:-}" ]]; then link_args+=(--version-name "$YTM_VERSION_NAME" --replace-version); fi
"$tools/aapt2" link -I "$platform" --manifest "$work/android/AndroidManifest.xml" \
    ${link_args[@]+"${link_args[@]}"} --java "$scratch" -o "$scratch/base.apk" "$scratch/resources.zip"
mapfile -t java_sources < <(find "$work/android/src" "$scratch/org" -name '*.java' | sort)
if [[ -n "${ANDROID_ECJ_JAR:-}" ]]; then
    java -jar "$ANDROID_ECJ_JAR" -8 -proc:none -warn:none -classpath "$platform" -d "$scratch/classes" "${java_sources[@]}"
else
    javac --release 8 -classpath "$platform" -d "$scratch/classes" "${java_sources[@]}"
fi
mapfile -t class_files < <(find "$scratch/classes" -name '*.class' | sort)
"$tools/d8" --release --lib "$platform" --min-api 26 --output "$scratch/dex" "${class_files[@]}" "${sdk_jars[@]}"
cp "$scratch/dex/"classes*.dex "$scratch/apk/"
for mapping in "${abi_mappings[@]}"; do
    IFS=: read -r abi target triple <<< "$mapping"
    cp "target/$target/android/libytm_rs.so" "$scratch/apk/lib/$abi/"
    if "$bin/llvm-readelf" -d "$scratch/apk/lib/$abi/libytm_rs.so" | grep 'libc++_shared.so' >/dev/null; then
        cp "$bin/../sysroot/usr/lib/$triple/libc++_shared.so" "$scratch/apk/lib/$abi/"
    fi
done
(cd "$scratch/apk" && zip -q -r "$scratch/base.apk" classes*.dex lib)
"$tools/zipalign" -P 16 -f 4 "$scratch/base.apk" "$scratch/aligned.apk"
"$tools/apksigner" sign --ks "$keystore" --ks-key-alias "$alias" --ks-pass "${ANDROID_KEYSTORE_PASS:-stdin}" --out "$out" "$scratch/aligned.apk"
"$tools/apksigner" verify "$out"
