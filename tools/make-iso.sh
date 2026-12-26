#!/bin/sh
# Makes an ISO for USB sticks, DVDs and virtual machines: make-iso.sh <undora.raw> <new file.iso>
# It needs the image of `cargo undora release`, root, and squashfs-tools, xorriso, mtools, dosfstools.
set -eu
[ $# -eq 2 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
image=$(realpath "$1") iso=$(realpath "$2")
case $image$iso in *[[:space:]]*) echo "the paths must have no spaces" >&2; exit 2 ;; esac
[ ! -e "$iso" ] || { echo "$iso is there already" >&2; exit 1; }
work=$(mktemp -d "$(dirname "$iso")/iso.XXXXXX")
disk=
clean() {
    umount -R "$work/changed" 2>/dev/null || true
    umount -R "$work/root" 2>/dev/null || true
    umount "$work/efi" 2>/dev/null || true
    [ -z "$disk" ] || losetup --detach "$disk"
    # A folder that is still mounted holds files of the image: then nothing is deleted.
    if grep -q " $work/" /proc/mounts; then echo "$work is still in use" >&2; else rm -rf --one-file-system "$work"; fi
}
trap clean EXIT
trap 'exit 1' INT TERM
cd "$work"
mkdir root efi changed upper scratch files files/live

disk=$(losetup --find --show --partscan --read-only "$image")
mount -o ro,subvol=@ "${disk}p2" root
mount -o ro,subvol=@log "${disk}p2" root/var/log
mount -o ro "${disk}p1" efi
# Whoever has this file could log in as root in an image that is made for the checks.
grep -q '^root:!' root/etc/shadow || { echo "$image is not the image of a release" >&2; exit 1; }

# The first part of the start finds the packed system on the stick and puts a layer in the memory
# over it. Only the ISO needs that, so live-boot goes into a copy and not into the system.
mount -t overlay overlay -o "lowerdir=root,upperdir=upper,workdir=scratch" changed
for folder in dev proc sys; do mount --rbind --make-rslave "/$folder" "changed/$folder"; done
mount -t tmpfs tmpfs changed/run
rm -f changed/etc/resolv.conf
cp /etc/resolv.conf changed/etc/resolv.conf
# Without the hooks of Undora, which would make a restore point here.
mkdir empty
mount --bind empty changed/etc/apt/apt.conf.d
kernel=$(basename "$(ls -v changed/boot/vmlinuz-* | tail -n 1)" | sed 's/^vmlinuz-//')
chroot changed sh -eu -c "
    export DEBIAN_FRONTEND=noninteractive
    apt-get -q update
    apt-get -q -y --no-install-recommends install live-boot live-boot-initramfs-tools
    mkinitramfs -o /tmp/initrd '$kernel'"
cp changed/tmp/initrd initrd
cp "root/boot/vmlinuz-$kernel" linux

# The same start as from the image: shim, then systemd-boot, both signed.
size=$(($(du --total --block-size=1M linux initrd efi/EFI | tail -n 1 | cut -f 1) + 16))
truncate --size="${size}M" efi.img
mkfs.vfat -F 32 -n UNDORA-ESP efi.img
printf 'timeout 5\ndefault undora.conf\nconsole-mode keep\nauto-entries no\n' > loader.conf
cat > undora.conf <<END
title Undora OS
linux /linux
initrd /initrd
options boot=live quiet panic=30
sort-key 1
END
sed -e 's/^title.*/& without the desktop/' -e 's/^options.*/& systemd.unit=multi-user.target/' \
    -e 's/^sort-key.*/sort-key 2/' undora.conf > undora-terminal.conf
mmd -i efi.img ::/EFI ::/loader ::/loader/entries
mcopy -i efi.img -s efi/EFI/BOOT efi/EFI/systemd ::/EFI/
mcopy -i efi.img linux initrd ::/
mcopy -i efi.img loader.conf ::/loader/loader.conf
mcopy -i efi.img undora.conf undora-terminal.conf ::/loader/entries/

# The list of disks in the image names those of the image. The ISO has none of them, and must not
# open the ones of an Undora that is installed on the computer.
mksquashfs root files/live/filesystem.squashfs -comp zstd -Xcompression-level 19 -b 1M -no-progress \
    -p 'etc/fstab f 644 0 0 echo "# The ISO needs no disk."' \
    -wildcards -e etc/fstab 'boot/efi/*' 'efi/*' 'tmp/*' 'var/tmp/*'
# A computer reads the EFI partition from a DVD by its entry for booting, from a stick by the GPT.
xorriso -as mkisofs -iso-level 3 -R -V UNDORA -o "$iso.part" \
    -partition_offset 16 -append_partition 2 0xef efi.img -appended_part_as_gpt \
    -c boot.catalog -e --interval:appended_partition_2:all:: -no-emul-boot files
mv "$iso.part" "$iso"
cd "$(dirname "$iso")"
sha256sum "$(basename "$iso")" | tee "$(basename "$iso").sha256"
