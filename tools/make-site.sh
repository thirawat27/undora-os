#!/bin/sh
# Puts the web page into a folder: make-site.sh <folder> [version]
# The page shows a download only with a version. To look at it: python3 -m http.server --directory <folder>
set -eu
[ $# -ge 1 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
folder=$1 version=${2:-}
mkdir -p "$folder/pictures"
folder=$(cd "$folder" && pwd)
cd "$(dirname "$0")/.."
cp -R web/. "$folder/"
sed "s/@VERSION@/$version/g" web/index.html > "$folder/index.html"
cp assets/logo/undora.svg "$folder/logo.svg"
# Only what the page names.
grep -o 'pictures/[a-z-]*\.[a-z0-9]*' web/index.html | sort -u | while read -r file; do
    cp "docs/screenshots/${file#pictures/}" "$folder/$file"
done
