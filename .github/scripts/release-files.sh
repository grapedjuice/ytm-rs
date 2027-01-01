#!/usr/bin/env bash
# Puts every file of a release under both of its names: the app's (aeri-...), and the one
# from before it was renamed (ytm-rs-...), which is all that copies from then look for when
# they update. Fails if any file is missing or empty, naming each; the AppImage, .rpm and
# Arch package may be missing (the release goes ahead without one whose build failed), but
# not empty. Run by the release workflow before it publishes.
#
#   bash .github/scripts/release-files.sh <version> <dir>
#
# src/update.rs asks for the same names (a test there lists the old ones).
set -euo pipefail

version=${1:?usage: release-files.sh <version> <dir>}
dir=${2:?usage: release-files.sh <version> <dir>}
deb=${version/-nightly./+nightly.}
dotted=${version//-/.}
required=(
  "-setup-$version.exe" "-setup-$version-arm64.exe"
  "-portable-$version.zip" "-portable-$version-arm64.zip"
  "-setup-$version-macos-aarch64.dmg" "-setup-$version-macos-x86_64.dmg"
  "-portable-$version-macos-aarch64.zip" "-portable-$version-macos-x86_64.zip"
  "-$version-linux-x86_64.tar.gz" "-portable-$version-linux-x86_64.tar.gz"
  "_${deb}_amd64.deb"
)
optional=(
  "-$version-linux-x86_64.AppImage"
  "-$version-linux-aarch64.AppImage"
  "-$dotted-1.x86_64.rpm" "-$dotted-1-x86_64.pkg.tar.zst"
)
failed=0
for file in "${required[@]}" "${optional[@]}"; do
  if [ -s "$dir/aeri$file" ]; then
    cp "$dir/aeri$file" "$dir/ytm-rs$file"
  elif [ -e "$dir/aeri$file" ]; then
    echo "::error::empty: aeri$file" >&2
    failed=1
  elif [[ " ${optional[*]} " == *" $file "* ]]; then
    echo "::warning::missing, going ahead without it: aeri$file (and so ytm-rs$file)"
  else
    echo "::error::missing: aeri$file (and so ytm-rs$file)" >&2
    failed=1
  fi
done
exit $failed
