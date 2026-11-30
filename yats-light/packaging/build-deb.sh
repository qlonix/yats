#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: $0 <binary-path> <version> <output-dir>" >&2
  exit 1
fi

binary=$1
version=$2
output_dir=$3
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)

dpkg --validate-version "$version"
mkdir -p -- "$output_dir"
work_dir=$(mktemp -d)
trap 'rm -rf -- "$work_dir"' EXIT
stage="$work_dir/debian/yats-light"
install -d -m 0755 "$stage/DEBIAN" "$stage/usr/share/applications"
install -D -m 0755 -- "$binary" "$stage/usr/bin/yats-light"
install -D -m 0644 -- "$repo_dir/yats-light/icons/icon.png" \
  "$stage/usr/share/icons/hicolor/512x512/apps/yats-light.png"
install -D -m 0644 -- "$repo_dir/src-tauri/resources/99-yats-touchpad.rules" \
  "$stage/usr/lib/udev/rules.d/99-yats-touchpad.rules"

cat > "$stage/usr/share/applications/yats-light.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=YATS Light
Exec=/usr/bin/yats-light
Icon=yats-light
Terminal=false
Categories=Utility;
DESKTOP
chmod 0644 "$stage/usr/share/applications/yats-light.desktop"

# dpkg-shlibdeps requires a source control file in its working directory.
cat > "$work_dir/debian/control" <<'CONTROL'
Source: yats-light
Maintainer: qlonix <qloopy@gmail.com>

Package: yats-light
Architecture: any
Description: YATS lightweight edition (GTK3) - the 32-bit (i386) Linux build
CONTROL

shlibs=$(cd "$work_dir" && dpkg-shlibdeps -O -e debian/yats-light/usr/bin/yats-light)
depends=$(sed -n 's/^shlibs:Depends=//p' <<< "$shlibs")
if [[ -z "$depends" ]]; then
  echo "dpkg-shlibdeps did not report dependencies for yats-light" >&2
  exit 1
fi

cat > "$stage/DEBIAN/control" <<CONTROL
Package: yats-light
Version: $version
Architecture: i386
Maintainer: qlonix <qloopy@gmail.com>
Depends: $depends
Description: YATS lightweight edition (GTK3) - the 32-bit (i386) Linux build
CONTROL
chmod 0644 "$stage/DEBIAN/control"

dpkg-deb --root-owner-group --build "$stage" "$output_dir/YATS_${version}_light_i386.deb"
