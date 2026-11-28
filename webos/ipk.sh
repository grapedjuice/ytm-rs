#!/bin/sh
# Package a native LG webOS TV .ipk from a built ARMv7 Linux binary.
#
#   webos/ipk.sh <binary> <version> <out dir>
#
# Uses `ares-package` when available; otherwise builds a standard opkg .ipk
# archive directly with `tar` and `ar` (no Node.js / webOS CLI required).
set -e

bin=$1
version=$2
out=$3
[ -f "$bin" ] && [ -n "$version" ] && [ -n "$out" ] || { echo "usage: $0 <binary> <version> <out dir>"; exit 1; }

root=$(cd "$(dirname "$0")/.." && pwd)
app_id="com.grapedjuice.ytmrs"
ipk_ver=$(echo "$version" | sed 's/-nightly\./+nightly./')
mkdir -p "$out"
out_abs=$(cd "$out" && pwd)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

stage="$work/stage"
mkdir -p "$stage" "$stage/data"
chmod 0777 "$stage/data"
cp "$bin" "$stage/ytm-rs"
chmod 755 "$stage/ytm-rs"
sed "s/\"version\": *\"[^\"]*\"/\"version\": \"$ipk_ver\"/" "$root/webos/appinfo.json" > "$stage/appinfo.json"
if command -v sips >/dev/null 2>&1; then
    sips -z 80 80 "$root/assets/icon/icon.png" --out "$stage/icon.png" >/dev/null
    sips -z 130 130 "$root/assets/icon/icon.png" --out "$stage/largeIcon.png" >/dev/null
    sips -p 1080 1920 --padColor 121212 "$root/assets/icon/icon.png" --out "$stage/splash.png" >/dev/null
elif command -v convert >/dev/null 2>&1; then
    convert "$root/assets/icon/icon.png" -resize 80x80 "$stage/icon.png"
    convert "$root/assets/icon/icon.png" -resize 130x130 "$stage/largeIcon.png"
    convert "$root/assets/icon/icon.png" -background "#121212" -gravity center -extent 1920x1080 "$stage/splash.png"
else
    cp "$root/assets/icon/icon.png" "$stage/icon.png"
    cp "$root/assets/icon/icon.png" "$stage/largeIcon.png"
    cp "$root/assets/icon/icon.png" "$stage/splash.png"
fi

if command -v ares-package >/dev/null 2>&1; then
    ares-package --no-minify -o "$out_abs" "$stage"
    # Rename if ares-package picked a different version/arch suffix.
    built=$(ls -t "$out_abs/${app_id}"_*.ipk 2>/dev/null | head -n1)
    target="$out_abs/${app_id}_${ipk_ver}_arm.ipk"
    if [ -n "$built" ] && [ "$built" != "$target" ]; then
        mv "$built" "$target"
    fi
    echo "Built $target"
    exit 0
fi

# Fallback: standard webOS opkg .ipk (`ar` containing debian-binary, control.tar.gz, data.tar.gz).
data="$work/data"
ctrl="$work/control"
mkdir -p "$data/usr/palm/applications/$app_id" "$ctrl"
cp -R "$stage"/* "$data/usr/palm/applications/$app_id/"
chmod 0777 "$data/usr/palm/applications/$app_id" "$data/usr/palm/applications/$app_id/data"

installed_size=$(du -sk "$data" | awk '{print $1}')
cat > "$ctrl/control" <<EOF
Package: $app_id
Version: $ipk_ver
Section: sound
Priority: optional
Architecture: arm
Installed-Size: $installed_size
Maintainer: grapedjuice <82706397+grapedjuice@users.noreply.github.com>
Homepage: https://github.com/grapedjuice/ytm-rs
Description: Native YouTube Music client
 A fast, native YouTube Music client for webOS TV with synced karaoke
 lyrics, themes, equalizer, Listen Together jams, and offline playback.
webOS-Package-Format-Version: 2
Source: {"source":"$app_id"}
EOF

# Build reproducible tar archives (BSD/macOS tar and GNU tar compatible).
printf "2.0\n" > "$work/debian-binary"
tar_own=""
if (cd "$ctrl" && tar --uid 0 --gid 0 -cf /dev/null ./control >/dev/null 2>&1); then
    tar_own="--uid 0 --gid 0"
elif (cd "$ctrl" && tar --owner=0 --group=0 -cf /dev/null ./control >/dev/null 2>&1); then
    tar_own="--owner=0 --group=0"
fi
(cd "$ctrl" && COPYFILE_DISABLE=1 tar $tar_own -czf "$work/control.tar.gz" ./control)
(cd "$data" && COPYFILE_DISABLE=1 tar $tar_own -czf "$work/data.tar.gz" ./usr)

target="$out_abs/${app_id}_${ipk_ver}_arm.ipk"
rm -f "$target"
(cd "$work" && ar -rcS "$target" debian-binary control.tar.gz data.tar.gz)
echo "Built $target"
