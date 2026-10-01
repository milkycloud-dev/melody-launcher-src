#!/usr/bin/env bash
set -euo pipefail

APPIMAGE="$(realpath "$1")"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

OFFSET="$("$APPIMAGE" --appimage-offset)"
head -c "$OFFSET" "$APPIMAGE" > "$WORK/runtime"
unsquashfs -q -n -o "$OFFSET" -d "$WORK/root" "$APPIMAGE" > /dev/null

shopt -s nullglob
DROPPED=("$WORK"/root/usr/lib/libwayland-*.so*)
if [ ${#DROPPED[@]} -eq 0 ]; then
  echo "$(basename "$APPIMAGE"): libwayland не вшит, образ не трогаю"
  exit 0
fi
rm -f "${DROPPED[@]}"

mksquashfs "$WORK/root" "$WORK/fs.sqfs" -comp gzip -b 131072 -root-owned -noappend -no-progress > /dev/null
cat "$WORK/runtime" "$WORK/fs.sqfs" > "$WORK/out.AppImage"
chmod 755 "$WORK/out.AppImage"
mv -f "$WORK/out.AppImage" "$APPIMAGE"
echo "$(basename "$APPIMAGE"): убраны ${DROPPED[*]##*/}"
