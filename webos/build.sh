#!/bin/sh
# Cross-compile ytm-rs for LG webOS TV (ARMv7 Linux) and package an installable .ipk.
#
#   sh webos/build.sh [out dir]
#
# Uses a local ARMv7 cross-linker if configured (`arm-linux-gnueabi-gcc` / `cargo-zigbuild`),
# or Docker (`ghcr.io/webosbrew/ndk-cmake` / Debian armel cross image) if available.
set -e

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/target/webos"}
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
target="armv7-unknown-linux-gnueabi"
bin="$root/target/$target/release/ytm-rs"

if command -v cargo-zigbuild >/dev/null 2>&1; then
    echo "Building with cargo-zigbuild ($target)..."
    cargo zigbuild --release --target "$target" --no-default-features --features webos
elif command -v arm-linux-gnueabi-gcc >/dev/null 2>&1 && [ -n "${PKG_CONFIG_SYSROOT_DIR:-}" -o -d /usr/arm-linux-gnueabi ]; then
    echo "Building with arm-linux-gnueabi-gcc ($target)..."
    export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER=arm-linux-gnueabi-gcc
    export PKG_CONFIG_ALLOW_CROSS=1
    cargo build --release --target "$target" --no-default-features --features webos
elif command -v docker >/dev/null 2>&1; then
    echo "Building inside Docker cross container ($target)..."
    docker run --rm -v "$root:/work" -w /work rust:bookworm sh -c '
        set -e
        dpkg --add-architecture armel
        apt-get update -qq
        apt-get install -y -qq gcc-arm-linux-gnueabi g++-arm-linux-gnueabi pkg-config libssl-dev:armel libasound2-dev:armel
        rustup target add armv7-unknown-linux-gnueabi
        export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER=arm-linux-gnueabi-gcc
        export CC_armv7_unknown_linux_gnueabi=arm-linux-gnueabi-gcc
        export CXX_armv7_unknown_linux_gnueabi=arm-linux-gnueabi-g++
        export PKG_CONFIG_ALLOW_CROSS=1
        export PKG_CONFIG_PATH=/usr/lib/arm-linux-gnueabi/pkgconfig
        cargo build --release --target armv7-unknown-linux-gnueabi --no-default-features --features webos
    '
else
    echo "No ARMv7 cross-toolchain found."
    echo "Install one of: cargo-zigbuild + zig, arm-linux-gnueabi-gcc (with armel OpenSSL/ALSA headers), or Docker."
    exit 1
fi

sh "$root/webos/ipk.sh" "$bin" "$version" "$out"
