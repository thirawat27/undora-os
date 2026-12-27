#!/bin/sh
# Installs the package undora-desktop on a plain Debian 13 in a folder, and compares the files, the users,
# the services and the diversions before, with and after it:
# check-desktop-package.sh <undora-desktop.deb> <new folder> [folder with packages, as in ~/.cache/undora/packages]
# It needs Debian 13, root, 3 GB, and the lists of `apt-get update`. With the last word it loads nothing: it
# takes the lists and the packages that the build of the image has left there. No session is started; that
# needs a computer with a screen.
set -eu
[ $# -ge 2 ] || { sed -n '2,/^set/s/^# //p' "$0" >&2; exit 2; }
package=$(realpath "$1") work=$2 loaded=${3:-}
umask 022
mkdir "$work"
work=$(realpath "$work")
root=$work/root
mkdir -p "$work/apt/archives/partial" "$root/var/lib/dpkg" "$root/var/lib/apt"
: > "$root/var/lib/dpkg/status"
# The words for apt that choose packages are no patterns for files.
set -f
export LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive APT_CONFIG="$work/apt/conf"

# apt works for the folder, but with the sources, the keys and the lists of this system.
cat > "$APT_CONFIG" <<END
Dir::State::status "$root/var/lib/dpkg/status";
Dir::State::extended_states "$root/var/lib/apt/extended_states";
Dir::Cache "$work/apt";
Dir::Cache::archives "$work/apt/archives";
APT::Install-Recommends "false";
APT::Architecture "$(dpkg --print-architecture)";
END
if [ -n "$loaded" ]; then
    find "$loaded/cache/apt/archives" -name '*.deb' -exec ln -s -t "$work/apt/archives" {} +
    key=/usr/share/keyrings/debian-archive-keyring.pgp
    for place in "http://deb.debian.org/debian trixie" "http://deb.debian.org/debian trixie-updates" \
        "http://security.debian.org/debian-security trixie-security"; do
        echo "deb [signed-by=$key] $place main"
    done > "$work/apt/sources.list"
    mkdir "$work/apt/none"
    cat >> "$APT_CONFIG" <<END
Dir::State::lists "$loaded/lib/apt/lists";
Dir::Etc::sourcelist "$work/apt/sources.list";
Dir::Etc::sourceparts "$work/apt/none";
Dir::Etc::preferencesparts "$work/apt/none";
Debug::NoLocking "true";
APT::Get::Download "false";
END
fi

# A Debian that has all that the desktop needs already. So what differs later comes from the desktop.
base="?essential ?priority(required) systemd-sysv"
# The build of the image does not load all of these.
[ -n "$loaded" ] || base="$base ?priority(important)"
needs=$(dpkg-deb --field "$package" Depends | tr ',' '\n' | sed 's/[(|].*//' | xargs)
# gtklock unlocks with the PAM rules of login but does not depend on it. Without them no password is right.
case " $needs " in *" login "*) ;; *) echo "the desktop does not depend on login: its lock could not be opened"; exit 1 ;; esac
# shellcheck disable=SC2086
apt-get --quiet=2 --yes --download-only install $base $needs > "$work/apt/log"
# shellcheck disable=SC2086
apt-get --quiet=2 --simulate install $base $needs | sed -n 's/^Inst \([^ ]*\) (\([^ ]*\) .*\[\([a-z0-9]*\)\]).*/\1 \2 \3/p' |
    while read -r name version architecture; do
        echo "${name}_$(echo "$version" | sed 's/:/%3a/')_$architecture.deb"
    done > "$work/files"
mkdir "$work/packages"
(cd "$work/apt/archives" && xargs cp -L -t "$work/packages" < "$work/files")
echo "a Debian with $(wc -l < "$work/files") packages"
while read -r file; do
    dpkg-deb --fsys-tarfile "$work/packages/$file" | tar -x -p --keep-directory-symlink -C "$root"
done < "$work/files"
cp "$package" "$work/packages/undora-desktop.deb"

# Runs inside of the folder.
cat > "$work/inside" <<'END'
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/root
shot() {
    folders='-path ./proc -o -path ./sys -o -path ./dev -o -path ./run -o -path ./tmp -o -path ./work -o -path ./var/lib/dpkg -o -path ./var/log -o -path ./var/cache'
    # shellcheck disable=SC2086
    (cd / && {
        find . \( $folders \) -prune -o -printf '%p %y %m %U:%G %l\n'
        find . \( $folders \) -prune -o -type f -exec sha256sum {} + | sed 's/^\([^ ]*\)  \(.*\)/\2 \1/'
    } | LC_ALL=C sort) > "/work/$1"
    dpkg-divert --list | LC_ALL=C sort > "/work/$1.diversions"
}
printf 'root:x:0:0:root:/root:/bin/bash\n' > /etc/passwd
printf 'root:x:0:\nmail:x:8:\nshadow:x:42:\nutmp:x:43:\nstaff:x:50:\n' > /etc/group
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 755 /usr/sbin/policy-rc.d
cd /work/packages
mv undora-desktop.deb ..
{
    dpkg --force-depends --install base-passwd_*.deb
    dpkg --force-depends --unpack ./*.deb
    dpkg --configure --pending
} > /work/log 2>&1 || { tail -n 30 /work/log; exit 1; }
[ -z "$(dpkg --audit)" ]
shot before
dpkg --install /work/undora-desktop.deb >> /work/log 2>&1 || { tail -n 30 /work/log; exit 1; }
[ -z "$(dpkg --audit)" ]
shot with
dpkg --listfiles undora-desktop | sed 's/^/./' > /work/owned
/usr/lib/undora/labwc/bin/labwc --version
! ldd /usr/lib/undora/labwc/bin/labwc /usr/bin/undora-desktop | grep 'not found'

# The tools of the command work without the rest of Undora OS, and what needs it says so: see docs/plumora.md.
[ "$(undora fix-layout 'l;ylfu')" = 'สวัสดี' ]
for words in 'restore-point list:needs the package `undora`' 'as-admin people:needs the package `undora`' \
    'no-such-command:unknown command'; do
    # shellcheck disable=SC2086
    if undora ${words%%:*} > /dev/null 2> /tmp/said || ! grep -qF "${words#*:}" /tmp/said; then
        echo "undora ${words%%:*} says: $(cat /tmp/said)"
        exit 1
    fi
done

# The language of the session, with a compositor that only says how it was started.
mkdir -p /tmp/fake /tmp/home
printf '#!/bin/sh\necho "$LANG $XKB_DEFAULT_LAYOUT $XKB_DEFAULT_OPTIONS $XDG_CONFIG_DIRS"\n' > /tmp/fake/labwc
chmod 755 /tmp/fake/labwc
mv /usr/lib/undora/labwc/bin/labwc /tmp/ours
mv /etc/default /tmp/default
mkdir /etc/default
says() { # what it shall say, and the variables of the login
    wanted=$1
    shift
    said=$(env -i HOME=/tmp/home PATH="/tmp/fake:$PATH" "$@" undora-session)
    [ "$said" = "$wanted /etc/xdg/undora:/etc/xdg" ] || { echo "$*: the session says: $said"; exit 1; }
}
says "de_DE.UTF-8 de grp:win_space_toggle" LANG=de_DE.UTF-8
says "C.UTF-8 us grp:win_space_toggle" LANG=
echo LANG=fr_FR.UTF-8 > /etc/default/locale
printf 'XKBLAYOUT=fr\nXKBOPTIONS=ctrl:nocaps\n' > /etc/default/keyboard
says "fr_FR.UTF-8 fr grp:win_space_toggle,ctrl:nocaps" LANG=
says "de_DE.UTF-8 fr grp:win_space_toggle,ctrl:nocaps" LANG=de_DE.UTF-8
# On Undora OS nothing chosen means Thai, whatever the login says.
: > /usr/share/undora/system
rm /etc/default/*
mv /etc/locale.conf /tmp/locale.conf 2>/dev/null || true
says "th_TH.UTF-8 us,th grp:win_space_toggle" LANG=de_DE.UTF-8
[ ! -e /tmp/locale.conf ] || mv /tmp/locale.conf /etc/
rm /usr/share/undora/system
rmdir /etc/default
mv /tmp/default /etc/default
mv /tmp/ours /usr/lib/undora/labwc/bin/labwc

dpkg --purge undora-desktop >> /work/log 2>&1 || { tail -n 30 /work/log; exit 1; }
shot after
END

# /proc/sys stays read-only: a trigger of procps would change the settings of the kernel that runs now.
# shellcheck disable=SC2016
unshare --mount --pid --fork --propagation private sh -eu -c '
    mkdir -p "$1/root/work" "$1/root/proc" "$1/root/dev" "$1/root/run" "$1/root/tmp"
    mount --bind "$1" "$1/root/work"
    mount -t proc proc "$1/root/proc"
    mount --bind -o ro /proc/sys "$1/root/proc/sys"
    mount -t tmpfs tmpfs "$1/root/dev"
    for name in null zero full random urandom tty; do
        : > "$1/root/dev/$name"
        mount --bind "/dev/$name" "$1/root/dev/$name"
    done
    ln -s /proc/self/fd "$1/root/dev/fd"
    mount -t tmpfs tmpfs "$1/root/run"
    mount -t tmpfs tmpfs "$1/root/tmp"
    exec chroot "$1/root" sh /work/inside' sh "$work"

# What programs of Debian write again whenever files come or go.
caches='^\./usr/share/(glib-2\.0/schemas/gschemas\.compiled|icons/[^/]*/icon-theme\.cache|applications/mimeinfo\.cache|mime/.*) '
# What postinst makes.
made='^\./usr/share/(undora/zenity(/.*)?|locale/[^ ]*(/LC_MESSAGES(/gtklock\.mo)?)?) '
cd "$work"
failed=0
complain() { # the title; the lines come from the input
    if grep . > complaint; then echo "$1:" && cat complaint && failed=1; fi
}
for shot in before with after; do grep -Ev "$caches" "$shot" > "$shot.lines"; done
LC_ALL=C comm -23 before.lines with.lines > gone
complain "the desktop changes or removes files that were there" < gone
LC_ALL=C comm -13 before.lines with.lines > new
complain "it puts files into /etc that others read" <<END
$(grep '^\./etc/' new | grep -Ev '^\./etc/xdg/(undora|mako|fuzzel)[/ ]' || true)
END
complain "dpkg does not know these files" <<END
$(grep -Ev "$made" new | cut -d ' ' -f 1 | grep -vxFf owned || true)
END
complain "it moves files aside" <<END
$(diff before.diversions with.diversions || true)
END
# The caches of icons come from Debian, which makes one for every folder where icons were put.
for shot in before after; do grep -v '/icon-theme\.cache ' "$shot" > "$shot.lines"; done
complain "after its removal this is different" <<END
$(diff before.lines after.lines || true; diff before.diversions after.diversions || true)
END
[ "$failed" = 0 ] || exit 1
echo "the desktop brings $(wc -l < new) files and folders, changes no other, and leaves nothing behind"
