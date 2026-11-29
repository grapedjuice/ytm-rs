#!/bin/sh
# Package an iOS YT Music.app bundle (and .ipa for device builds).
#
#   sh ios/bundle.sh <binary> <version> <out dir> [sim|device]
set -e

bin=$1
version=$2
out=$3
kind=${4:-sim}
[ -f "$bin" ] && [ -n "$version" ] && [ -n "$out" ] || { echo "usage: $0 <binary> <version> <out dir> [sim|device]"; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
icon="$here/../assets/icon/icon.png"
mkdir -p "$out"
out_abs=$(cd "$out" && pwd)
app="$out_abs/YT Music.app"

rm -rf "$app"
mkdir -p "$app"
cp "$bin" "$app/ytm-rs"
chmod 755 "$app/ytm-rs"

short_ver=${version%%-*}
sed "s/@VERSION@/$short_ver/g" "$here/Info.plist" > "$app/Info.plist"
if command -v plutil >/dev/null 2>&1; then
    plutil -convert binary1 "$app/Info.plist"
fi

# Generate opaque iOS icon PNGs (iOS rejects icons with an alpha channel).
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
make_icon() {
    px=$1
    name=$2
    if command -v sips >/dev/null 2>&1; then
        sips -z "$px" "$px" -s format jpeg -s formatOptions 100 "$icon" --out "$tmp/icon_${px}.jpg" >/dev/null
        sips -s format png "$tmp/icon_${px}.jpg" --out "$app/$name" >/dev/null
    else
        cp "$icon" "$app/$name"
    fi
}

make_icon 120 "AppIcon60x60@2x.png"
make_icon 180 "AppIcon60x60@3x.png"
make_icon 152 "AppIcon76x76@2x.png"
make_icon 167 "AppIcon83.5x83.5@2x.png"
make_icon 1024 "AppIcon1024x1024.png"

sign_id=${CODESIGN_IDENTITY:--}
codesign --force --sign "$sign_id" "$app"
echo "Bundled $app"

if [ "$kind" = "device" ]; then
    payload_root="$tmp/ipa"
    mkdir -p "$payload_root/Payload"
    cp -R "$app" "$payload_root/Payload/YT Music.app"
    ipa="$(dirname "$out_abs")/ytm-rs_${version}_ios.ipa"
    rm -f "$ipa"
    (cd "$payload_root" && zip -qry "$ipa" Payload)
    echo "Packaged $ipa"
fi
