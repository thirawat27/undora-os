#!/bin/sh
# Makes the apt repository of Undora: make-repository.sh <new folder> <key id> <package...>
# The names of the packages end with their architecture, as in undora_0.1.0_arm64.deb.
# It needs apt-utils and gnupg, and the secret key in the keyring of gpg.
set -eu
[ $# -ge 3 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
folder=$1 key=$2
shift 2
mkdir "$folder"
mkdir -p "$folder/pool/main"
cp -- "$@" "$folder/pool/main/"
cd "$folder"
architectures=$(for package in pool/main/*.deb; do
    package=${package%.deb}
    echo "${package##*_}"
done | sort -u | xargs)
for architecture in $architectures; do
    packages=dists/trixie/main/binary-$architecture/Packages
    mkdir -p "${packages%/*}"
    apt-ftparchive --arch "$architecture" packages pool > "$packages"
    gzip --keep --no-name "$packages"
done
apt-ftparchive -o APT::FTPArchive::Release::Origin=Undora \
    -o APT::FTPArchive::Release::Label=Undora \
    -o APT::FTPArchive::Release::Suite=trixie \
    -o APT::FTPArchive::Release::Codename=trixie \
    -o APT::FTPArchive::Release::Architectures="$architectures" \
    -o APT::FTPArchive::Release::Components=main \
    release dists/trixie > Release.new
mv Release.new dists/trixie/Release
gpg --batch --yes --local-user "$key" --clearsign --output dists/trixie/InRelease dists/trixie/Release
gpg --batch --yes --local-user "$key" --armor --detach-sign --output dists/trixie/Release.gpg dists/trixie/Release
