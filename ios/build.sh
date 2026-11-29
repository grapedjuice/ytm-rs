#!/bin/sh
# Cross-compile ytm-rs for iOS Simulator and iOS Device and package .app / .ipa artifacts.
#
#   sh ios/build.sh [out dir]
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/target/ios"}
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)

detect_developer_dir() {
    if [ -n "${DEVELOPER_DIR:-}" ] && xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
        return 0
    fi
    if xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
        return 0
    fi
    for candidate in \
        /Applications/Xcode*.app/Contents/Developer \
        /Volumes/*/Applications/Xcode*.app/Contents/Developer; do
        if [ -d "$candidate" ] && DEVELOPER_DIR="$candidate" xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
            export DEVELOPER_DIR="$candidate"
            return 0
        fi
    done
    if command -v mdfind >/dev/null 2>&1; then
        for app in $(mdfind "kMDItemCFBundleIdentifier == 'com.apple.dt.Xcode'" 2>/dev/null); do
            if [ -d "$app/Contents/Developer" ] && DEVELOPER_DIR="$app/Contents/Developer" xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
                export DEVELOPER_DIR="$app/Contents/Developer"
                return 0
            fi
        done
    fi
    echo "Could not locate full Xcode with iPhoneOS SDK." >&2
    exit 1
}

detect_developer_dir
echo "Using DEVELOPER_DIR=$DEVELOPER_DIR"

export IPHONEOS_DEPLOYMENT_TARGET=15.0
unset SDKROOT

IOS_SDK=$(xcrun --sdk iphoneos --show-sdk-path)
SIM_SDK=$(xcrun --sdk iphonesimulator --show-sdk-path)
IOS_CC=$(xcrun --sdk iphoneos --find clang)
IOS_CXX=$(xcrun --sdk iphoneos --find clang++)
IOS_AR=$(xcrun --sdk iphoneos --find ar)
SIM_CC=$(xcrun --sdk iphonesimulator --find clang)
SIM_CXX=$(xcrun --sdk iphonesimulator --find clang++)
SIM_AR=$(xcrun --sdk iphonesimulator --find ar)

export CC_aarch64_apple_ios="$IOS_CC"
export CXX_aarch64_apple_ios="$IOS_CXX"
export AR_aarch64_apple_ios="$IOS_AR"
export CFLAGS_aarch64_apple_ios="-arch arm64 -isysroot $IOS_SDK -miphoneos-version-min=15.0"
export CXXFLAGS_aarch64_apple_ios="-arch arm64 -isysroot $IOS_SDK -miphoneos-version-min=15.0"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_ios="-isysroot $IOS_SDK -target arm64-apple-ios15.0"

export CC_aarch64_apple_ios_sim="$SIM_CC"
export CXX_aarch64_apple_ios_sim="$SIM_CXX"
export AR_aarch64_apple_ios_sim="$SIM_AR"
export CFLAGS_aarch64_apple_ios_sim="-arch arm64 -isysroot $SIM_SDK -mios-simulator-version-min=15.0"
export CXXFLAGS_aarch64_apple_ios_sim="-arch arm64 -isysroot $SIM_SDK -mios-simulator-version-min=15.0"
export BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_ios_sim="-isysroot $SIM_SDK -target arm64-apple-ios15.0-simulator"

if [ -z "${LIBCLANG_PATH:-}" ]; then
    for dir in \
        "$DEVELOPER_DIR/Toolchains/XcodeDefault.xctoolchain/usr/lib" \
        /Library/Developer/CommandLineTools/usr/lib; do
        if [ -f "$dir/libclang.dylib" ]; then
            export LIBCLANG_PATH="$dir"
            break
        fi
    done
fi

rustup target add aarch64-apple-ios-sim aarch64-apple-ios >/dev/null 2>&1 || true

targets=${IOS_TARGETS:-all}

if [ "$targets" = "all" ] || [ "$targets" = "sim" ]; then
    echo "Building ytm-rs for iOS Simulator (aarch64-apple-ios-sim)..."
    cargo build --release --target aarch64-apple-ios-sim --no-default-features --features mobile
    sh "$root/ios/bundle.sh" "$root/target/aarch64-apple-ios-sim/release/ytm-rs" "$version" "$out/sim" sim
fi

if [ "$targets" = "all" ] || [ "$targets" = "device" ]; then
    echo "Building ytm-rs for iOS Device (aarch64-apple-ios)..."
    cargo build --release --target aarch64-apple-ios --no-default-features --features mobile
    sh "$root/ios/bundle.sh" "$root/target/aarch64-apple-ios/release/ytm-rs" "$version" "$out/device" device
fi
