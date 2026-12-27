#!/bin/sh
# Makes the package that tells a plain Debian about our apt repository: make-setup-package.sh <folder>
# It holds only the key and the source, so that nobody has to type them. It needs dpkg-deb.
set -eu
[ $# -eq 1 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
folder=$(realpath "$1")
# Raise this when the key, the source or anything below changes: installed systems get it as an update.
version=1
parts=$(realpath "$(dirname "$0")/../image/package")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
umask 022
root=$work/root
mkdir -p "$root/DEBIAN"
install -D -m 644 -t "$root/usr/share/keyrings" "$parts/undora-archive-keyring.asc"
install -D -m 644 -t "$root/etc/apt/sources.list.d" "$parts/undora.sources"
echo /etc/apt/sources.list.d/undora.sources > "$root/DEBIAN/conffiles"
# Undora OS has the same two files from its package undora.
cat > "$root/DEBIAN/control" <<END
Package: undora-archive-keyring
Version: $version
Architecture: all
Maintainer: Thirawat27 <96830223+thirawat27@users.noreply.github.com>
Section: misc
Priority: optional
Conflicts: undora
Homepage: https://thirawat27.github.io/undora-os/
Description: Key and source of the apt repository of Undora
 With this package, apt and the app store find the desktop of Undora and its updates.
 It installs nothing else: the desktop is the package undora-desktop.
END
# The same content makes the same file.
export SOURCE_DATE_EPOCH=1798300800
find "$root" -exec touch --no-dereference --date="@$SOURCE_DATE_EPOCH" {} +
dpkg-deb --root-owner-group -Zxz --build "$root" "$folder/undora-archive-keyring_${version}_all.deb" > /dev/null
