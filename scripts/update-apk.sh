#!/usr/bin/env bash
# Actualiza el fork Android a partir del último release estable de Aeri
# (grapedjuice/ytm-rs) y lo compila. Con --install lo instala por adb.
#   scripts/update-apk.sh [--install]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

git remote get-url upstream >/dev/null 2>&1 || git remote add upstream https://github.com/grapedjuice/ytm-rs.git

current=$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)
git fetch upstream --tags --force
latest_tag=$(git tag -l 'v*' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -1 || true)
if [ -z "$latest_tag" ]; then
  echo "No se encontró ningún tag de release en upstream." >&2
  exit 1
fi
latest=${latest_tag#v}
echo "Base actual: $current · Último release upstream: $latest ($latest_tag)"

if [ "$current" != "$latest" ]; then
  echo "Fusionando upstream $latest_tag en $(git branch --show-current)…"
  if ! git merge --no-edit "$latest_tag"; then
    echo "Hay conflictos de merge: resuélvelos, haz commit y ejecuta de nuevo el script." >&2
    exit 1
  fi
  # versionCode/versionName del APK: al día con la versión nueva
  code=$(grep -o 'android:versionCode="[0-9]*"' android/native/AndroidManifest.xml | grep -o '[0-9]*' || echo 500)
  newcode=$((code + 1))
  sed -i "s/android:versionCode=\"$code\" android:versionName=\"[^\"]*\"/android:versionCode=\"$newcode\" android:versionName=\"$latest-android.1\"/" android/native/AndroidManifest.xml
fi

bash scripts/build-apk.sh "${1:-}"
