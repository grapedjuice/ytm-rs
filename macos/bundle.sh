#!/bin/sh
# Make ytm-rs.app from a built binary:
#   macos/bundle.sh target/release/ytm-rs 0.2.24 out [portable]
# With `portable`, the app keeps its data in a folder beside itself (see portable.txt).
# Default builds are signed ad hoc, so macOS asks before their first
# launch: right-click it and pick Open, or run `xattr -dr com.apple.quarantine ytm-rs.app`.
set -e

bin=$1
version=$2
out=$3
kind=$4
[ -n "$bin" ] && [ -n "$version" ] && [ -n "$out" ] || { echo "usage: $0 <binary> <version> <out dir>"; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
icon="$here/../assets/icon/icon-macos.png"
app="$out/ytm-rs.app"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/ytm-rs"
chmod 755 "$app/Contents/MacOS/ytm-rs"
# macOS wants numbers only: a nightly (0.2.34-nightly.20261110) shows as its base version.
sed "s/@VERSION@/${version%%-*}/g" "$here/Info.plist" > "$app/Contents/Info.plist"

# The Dock and Finder icon, at each size iconutil takes up to the 256 px source. icon-macos.png is
# the classic icon shrunk to sit among the Dock's other icons, like the one src/appicon.rs draws.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
set=$tmp/ytm-rs.iconset
mkdir "$set"
for spec in 16:16x16 32:16x16@2x 32:32x32 64:32x32@2x 128:128x128 256:128x128@2x 256:256x256; do
    sips -z "${spec%%:*}" "${spec%%:*}" "$icon" --out "$set/icon_${spec#*:}.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/ytm-rs.icns"

# Before signing: the signature seals everything in Resources.
[ "$kind" = portable ] && cp "$here/portable.txt" "$app/Contents/Resources/portable.txt"

# macOS 26 introduced third-party Control Center controls. The extension has
# its own minimum version so older systems can still run the containing app.
identity=${YTM_MACOS_SIGN_IDENTITY:--}
sdk=$(xcrun --sdk macosx --show-sdk-version)
if [ "${sdk%%.*}" -ge 26 ] && xcodebuild -version >/dev/null 2>&1; then
    control="$here/RecognitionControl"
    plugins="$app/Contents/PlugIns"
    xcodebuild -quiet -project "$control/RecognitionControl.xcodeproj" -target RecognitionControl \
        -configuration Release ARCHS="$(lipo -archs "$bin")" ONLY_ACTIVE_ARCH=NO \
        SYMROOT="$tmp/build" OBJROOT="$tmp/objects" CODE_SIGNING_ALLOWED=NO \
        MARKETING_VERSION="${version%%-*}" CURRENT_PROJECT_VERSION="${version%%-*}"
    mkdir -p "$plugins"
    ext="$plugins/RecognitionControl.appex"
    cp -R "$tmp/build/Release/RecognitionControl.appex" "$ext"
    # WidgetKit resolves its display name before the Rust app starts. Package the
    # same Fluent message used by tr! in Apple's strings-file format.
    for locale in "$here"/../locales/*; do
        label=$(sed -n 's/^recognize-song = //p' "$locale/toasts.ftl")
        [ -n "$label" ] || continue
        lang=$(basename "$locale")
        [ "$lang" = en-US ] && lang=en
        strings="$ext/Contents/Resources/$lang.lproj"
        mkdir -p "$strings"
        plutil -create binary1 "$strings/Localizable.strings"
        plutil -insert recognize-song -string "$label" "$strings/Localizable.strings"
    done
    codesign --force --sign "$identity" --entitlements "$control/Entitlements.plist" "$ext"
else
    echo "Bundling without the Control Center extension (requires Xcode 26 or later)." >&2
fi
codesign --force --sign "$identity" "$app"
echo "Made $app"
