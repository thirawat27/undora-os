#!/bin/sh
# Checks the image for containers from the inside: check.sh <version>
# docker run --rm --volume "$PWD/docker/check.sh:/check.sh:ro" <image> sh /check.sh <version>
set -eu
[ $# -eq 1 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
version=$1
export DEBIAN_FRONTEND=noninteractive
fail() { echo "FAILED: $1" >&2; exit 1; }
name() { (. /etc/os-release && echo "$ID $VERSION_ID"); }

[ "$(name)" = "undora $version" ] || fail "the system calls itself $(name)"
[ -z "$(ls /var/lib/apt/lists)" ] || fail "lists of packages are left in the image"
[ -z "$(dpkg --audit)" ] || fail "a package is only half installed"
echo "ok: it is Undora OS $version"

candidate() { apt-cache policy "$1" | sed -n 's/^ *Candidate: //p'; }
# What was there before a release stays in the caches of GitHub for ten minutes.
for try in $(seq 15); do
    apt-get update -qq --error-on=any
    [ "$(candidate undora)" != "$version" ] || break
    sleep 60
done
[ "$(candidate undora)" = "$version" ] || fail "apt does not offer Undora $version"
apt-cache policy undora-desktop | grep -F "https://thirawat27.github.io/undora-os" > /dev/null || fail "apt does not know the packages of Undora"
apt-get install -s undora-desktop > /dev/null || fail "the desktop could not be installed"
echo "ok: apt offers Undora $version, the desktop $(candidate undora-desktop), and all that it needs"

apt-get install -qq -y --no-install-recommends hello > /dev/null 2>&1 || fail "a program of Debian could not be installed"
[ "$(hello --greeting='สวัสดี')" = "สวัสดี" ] || fail "a program of Debian does not run, or loses text"
echo "ok: a program of Debian is installed and runs"

apt-get install -qq -y --reinstall base-files > /dev/null 2>&1 || fail "base-files could not be installed again"
[ "$(name)" = "undora $version" ] || fail "an update of Debian takes the name away"
echo "ok: the name stays after an update of Debian"
