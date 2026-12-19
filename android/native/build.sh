#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export ANDROID_NDK_ROOT=$ANDROID_NDK_HOME
export NDK=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64
export PATH="$NDK/bin:$PATH"
export BINDGEN_EXTRA_CLANG_ARGS="--sysroot=$NDK/sysroot -isystem $NDK/lib/clang/18/include -D__ANDROID_API__=26"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_STRIP=debuginfo CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false CARGO_PROFILE_DEV_OVERFLOW_CHECKS=false
for arch in "${@:-aarch64}"; do
    triple=$arch-linux-android
    export CC_${arch}_linux_android=${triple}26-clang CXX_${arch}_linux_android=${triple}26-clang++ AR_${arch}_linux_android=llvm-ar
    export CARGO_TARGET_${arch^^}_LINUX_ANDROID_LINKER=${triple}26-clang
    cargo rustc --locked --target "$triple" -- -C link-arg=-Wl,-z,max-page-size=16384
done
./package.sh "$@"
