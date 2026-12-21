#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
BT=${BT:-$ANDROID_HOME/build-tools/35.0.0}
PLATFORM=${PLATFORM:-$ANDROID_HOME/platforms/android-35/android.jar}
NDK=${NDK:-$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64}
out=$(pwd)/../build/native
mkdir -p "$out"/{res/drawable-nodpi,classes,gen}
cp ../../assets/icon/icon.png "$out/res/drawable-nodpi"
"$BT/aapt2" compile --dir "$out/res" -o "$out/res.zip"
"$BT/aapt2" link -I "$PLATFORM" --manifest AndroidManifest.xml --java "$out/gen" -o "$out/base.apk" "$out/res.zip"
compiler=(javac -source 8 -target 8)
if [[ -n ${ECJ:-} ]]; then compiler=(java -jar "$ECJ" -1.8); fi
"${compiler[@]}" -encoding UTF-8 -classpath "$PLATFORM" -d "$out/classes" *.java "$out/gen/app/aerimusic/android/R.java"
"$BT/d8" --min-api 26 --lib "$PLATFORM" --output "$out" "$out"/classes/app/aerimusic/android/*.class
if [[ ${1:-} == java ]]; then exit 0; fi
target=${CARGO_TARGET_DIR:-"$PWD/target"}
cd "$out"
zip -q base.apk classes.dex
for arch in "${@:-aarch64}"; do
    abi=$arch
    if [[ $arch == aarch64 ]]; then abi=arm64-v8a; fi
    mkdir -p "lib/$abi"
    triple=$arch-linux-android
    "$NDK/bin/llvm-strip" --strip-unneeded "$target/$triple/${PROFILE:-debug}/libaeri.so" -o "lib/$abi/libaeri.so"
    if readelf -d "lib/$abi/libaeri.so" | grep -q libc++_shared; then
        cp "$NDK/sysroot/usr/lib/$triple/libc++_shared.so" "lib/$abi/"
    fi
    zip -q base.apk lib/"$abi"/*.so
done
"$BT/zipalign" -f -P 16 4 base.apk aligned.apk
KEYSTORE=${AERI_KEYSTORE:-../debug.jks}
if [[ ! -f "$KEYSTORE" ]]; then
    mkdir -p "$(dirname "$KEYSTORE")"
    keytool -genkeypair -keystore "$KEYSTORE" -storepass android -alias debug -keypass android -keyalg RSA -validity 10000 -dname CN=AndroidDebug
fi
"$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass pass:android --out Aeri-Native.apk aligned.apk
"$BT/apksigner" verify --verbose Aeri-Native.apk
