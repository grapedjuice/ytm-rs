#!/bin/sh
# Package an installable Android APK from a compiled arm64 libytm_rs.so.
#
#   sh android/apk.sh <libytm_rs.so> <version> <out dir>
set -e

lib=$1
version=$2
out=$3
[ -f "$lib" ] && [ -n "$version" ] && [ -n "$out" ] || { echo "usage: $0 <libytm_rs.so> <version> <out dir>"; exit 1; }

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
icon="$root/assets/icon/icon.png"

SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-"$HOME/Library/Android/sdk"}}
if [ ! -d "$SDK" ]; then
    echo "Android SDK not found at $SDK" >&2
    exit 1
fi

if [ -z "${JAVA_HOME:-}" ] && [ -d /opt/homebrew/opt/openjdk@17 ]; then
    export JAVA_HOME=/opt/homebrew/opt/openjdk@17
fi
if [ -n "${JAVA_HOME:-}" ]; then
    export PATH="$JAVA_HOME/bin:$PATH"
fi

BUILD_TOOLS=$(ls -d "$SDK"/build-tools/* 2>/dev/null | sort -V | tail -n1)
[ -n "$BUILD_TOOLS" ] || { echo "No Android build-tools found under $SDK/build-tools" >&2; exit 1; }

PLATFORM_JAR=""
for api in 35 36 34; do
    if [ -f "$SDK/platforms/android-$api/android.jar" ]; then
        PLATFORM_JAR="$SDK/platforms/android-$api/android.jar"
        break
    fi
done
if [ -z "$PLATFORM_JAR" ]; then
    PLATFORM_JAR=$(ls -d "$SDK"/platforms/android-*/android.jar 2>/dev/null | sort -V | tail -n1)
fi
[ -f "$PLATFORM_JAR" ] || { echo "No android.jar found under $SDK/platforms" >&2; exit 1; }

AAPT2="$BUILD_TOOLS/aapt2"
D8="$BUILD_TOOLS/d8"
ZIPALIGN="$BUILD_TOOLS/zipalign"
APKSIGNER="$BUILD_TOOLS/apksigner"

mkdir -p "$out"
out_abs=$(cd "$out" && pwd)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

res="$work/res"
mkdir -p \
    "$res/mipmap-mdpi" \
    "$res/mipmap-hdpi" \
    "$res/mipmap-xhdpi" \
    "$res/mipmap-xxhdpi" \
    "$res/mipmap-xxxhdpi"

make_mipmap() {
    dir="$res/mipmap-$1"
    px=$2
    if command -v sips >/dev/null 2>&1; then
        sips -z "$px" "$px" "$icon" --out "$dir/ic_launcher.png" >/dev/null
    else
        cp "$icon" "$dir/ic_launcher.png"
    fi
    cp "$dir/ic_launcher.png" "$dir/ic_launcher_round.png"
}

make_mipmap mdpi 48
make_mipmap hdpi 72
make_mipmap xhdpi 96
make_mipmap xxhdpi 144
make_mipmap xxxhdpi 192

sed "s/@VERSION@/$version/g" "$here/AndroidManifest.xml" > "$work/AndroidManifest.xml"

"$AAPT2" compile --dir "$res" -o "$work/res.zip"
"$AAPT2" link \
    -I "$PLATFORM_JAR" \
    --manifest "$work/AndroidManifest.xml" \
    -o "$work/base.apk" \
    "$work/res.zip"

classes="$work/classes"
mkdir -p "$classes" "$work/dex"
javac --release 11 -cp "$PLATFORM_JAR" -d "$classes" "$here/java/io/github/grapedjuice/ytmrs/MainActivity.java"
"$D8" --min-api 26 --lib "$PLATFORM_JAR" --output "$work/dex" $(find "$classes" -name '*.class')

stage="$work/stage"
mkdir -p "$stage/lib/arm64-v8a"
cp "$work/dex/classes.dex" "$stage/classes.dex"
cp "$lib" "$stage/lib/arm64-v8a/libytm_rs.so"

cp "$work/base.apk" "$work/unaligned.apk"
(cd "$stage" && zip -q "$work/unaligned.apk" classes.dex && zip -q -0 "$work/unaligned.apk" lib/arm64-v8a/libytm_rs.so)

"$ZIPALIGN" -P 16 -f 4 "$work/unaligned.apk" "$work/aligned.apk"

keystore=${ANDROID_KEYSTORE:-"$HOME/.android/debug.keystore"}
key_alias=${ANDROID_KEY_ALIAS:-androiddebugkey}
key_pass=${ANDROID_KEY_PASS:-android}
if [ ! -f "$keystore" ]; then
    mkdir -p "$(dirname "$keystore")"
    keytool -genkeypair -v -keystore "$keystore" \
        -storepass "$key_pass" -alias "$key_alias" -keypass "$key_pass" \
        -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=Android Debug,O=Android,C=US" >/dev/null 2>&1
fi

target="$out_abs/ytm-rs_${version}_arm64.apk"
rm -f "$target"
"$APKSIGNER" sign \
    --ks "$keystore" \
    --ks-key-alias "$key_alias" \
    --ks-pass "pass:$key_pass" \
    --key-pass "pass:$key_pass" \
    --out "$target" \
    "$work/aligned.apk"

echo "Built $target"
