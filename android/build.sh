#!/bin/sh
# Cross-compile ytm-rs for Android (arm64-v8a) and package an installable .apk.
#
#   sh android/build.sh [out dir]
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/target/android"}
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)

SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-"$HOME/Library/Android/sdk"}}
NDK=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -n1)}}
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    echo "Android NDK not found under $SDK/ndk. Install an NDK (e.g. ndk;27.2.12479018) or set ANDROID_NDK_HOME." >&2
    exit 1
fi

HOST_TAG=""
for tag in darwin-arm64 darwin-x86_64 linux-x86_64; do
    if [ -d "$NDK/toolchains/llvm/prebuilt/$tag/bin" ]; then
        HOST_TAG="$tag"
        break
    fi
done
[ -n "$HOST_TAG" ] || { echo "Could not find LLVM prebuilt toolchain in $NDK" >&2; exit 1; }

BIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
SYSROOT="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/sysroot"
API=26
CC="$BIN/aarch64-linux-android${API}-clang"
CXX="$BIN/aarch64-linux-android${API}-clang++"
AR="$BIN/llvm-ar"
RANLIB="$BIN/llvm-ranlib"

[ -x "$CC" ] || { echo "Missing NDK compiler at $CC" >&2; exit 1; }

if [ -z "${LIBCLANG_PATH:-}" ]; then
    for dir in \
        /Library/Developer/CommandLineTools/usr/lib \
        /Applications/Xcode*.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib \
        /Volumes/*/Applications/Xcode*.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib \
        "$NDK/toolchains/llvm/prebuilt/$HOST_TAG/lib"; do
        if [ -f "$dir/libclang.dylib" ] || [ -f "$dir/libclang.so" ]; then
            export LIBCLANG_PATH="$dir"
            break
        fi
    done
fi

export ANDROID_HOME="$SDK"
export ANDROID_NDK_HOME="$NDK"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC"
export CC_aarch64_linux_android="$CC"
export CXX_aarch64_linux_android="$CXX"
export AR_aarch64_linux_android="$AR"
export RANLIB_aarch64_linux_android="$RANLIB"
export CXXSTDLIB_aarch64_linux_android="c++_static"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android="--sysroot=$SYSROOT -target aarch64-linux-android${API}"

rustup target add aarch64-linux-android >/dev/null 2>&1 || true

echo "Building ytm-rs for Android (aarch64-linux-android, NDK $(basename "$NDK"))..."
cargo build --release --lib --target aarch64-linux-android --no-default-features --features mobile

sh "$root/android/apk.sh" "$root/target/aarch64-linux-android/release/libytm_rs.so" "$version" "$out"
