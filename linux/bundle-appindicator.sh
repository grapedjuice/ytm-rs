#!/bin/sh
# Bundle libayatana-appindicator3 and its non-GTK transitive dependencies beside the
# binary for distro-independent Linux packages (AppImage and tarballs), so Close to tray
# works on systems without libayatana-appindicator installed (e.g. Fedora Atomic).
#
#   linux/bundle-appindicator.sh <dest lib dir> [license dir]
set -e

dest=$1
license_dir=$2
[ -n "$dest" ] || { echo "usage: $0 <dest lib dir> [license dir]"; exit 1; }

ldconfig=$(command -v ldconfig || echo /sbin/ldconfig)
cache=$("$ldconfig" -p)
mkdir -p "$dest"

libs="
libdbusmenu-glib.so.4
libdbusmenu-gtk3.so.4
libayatana-ido3-0.4.so.0
libayatana-indicator3.so.7
libayatana-appindicator3.so.1
"

for soname in $libs; do
    path=$(printf '%s\n' "$cache" | awk -v lib="$soname" '$1 == lib { print $NF; exit }')
    if [ -z "$path" ] || [ ! -f "$path" ]; then
        echo "bundle-appindicator: $soname not found in ldconfig cache" >&2
        exit 1
    fi
    cp -L "$path" "$dest/$soname"
    chmod 644 "$dest/$soname"
done

if [ -n "$license_dir" ]; then
    mkdir -p "$license_dir"
    out="$license_dir/LICENSE-appindicator.txt"
    : > "$out"
    for pkg in libayatana-appindicator3-1 libayatana-indicator3-7 libayatana-ido3-0.4-0 libdbusmenu-gtk3-4 libdbusmenu-glib4; do
        doc="/usr/share/doc/$pkg/copyright"
        if [ -f "$doc" ]; then
            printf '=== %s ===\n\n' "$pkg" >> "$out"
            cat "$doc" >> "$out"
            printf '\n' >> "$out"
        fi
    done
    [ -s "$out" ] || rm -f "$out"
fi
