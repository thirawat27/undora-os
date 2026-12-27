#!/bin/sh
# Makes the folder from which the image for containers is built: context.sh <version> <new folder>
# It needs dpkg-deb. Then: docker build --tag undora-os <folder>
set -eu
[ $# -eq 2 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
version=$1 folder=$2
here=$(realpath "$(dirname "$0")")
mkdir "$folder"
cp "$here/Dockerfile" "$folder/"
sh "$here/../tools/make-setup-package.sh" "$folder"
mv "$folder"/undora-archive-keyring_*_all.deb "$folder/undora-archive-keyring.deb"
# The same name as that of an installed system, from the script that gives it.
sed -n "/^cat > \/etc\/os-release <<'END'\$/,/^END\$/p" "$here/../image/package/undora/postinst" |
    sed "1d; \$d; s/@VERSION@/$version/" > "$folder/os-release"
grep -qx "VERSION_ID=\"$version\"" "$folder/os-release" || { echo "no name for the system was found" >&2; exit 1; }
