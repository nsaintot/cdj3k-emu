#!/bin/bash
# Builds the root file system of the install guest in $1 from the stage it runs
# in. The shell tools are BusyBox applets, as on a deck. The programs a deck has
# as real binaries, the X server and the libraries the updaters link come from
# this stage, each with the shared libraries ldd lists for it.
set -euo pipefail
root=$1
lib=/usr/lib/aarch64-linux-gnu
xkb=/usr/share/X11/xkb

programs=(
  /usr/bin/bash /usr/bin/mount /usr/bin/umount /usr/bin/pgrep /usr/bin/pkill /usr/bin/taskset
  /usr/sbin/blkid /usr/sbin/blockdev /usr/sbin/cryptsetup /usr/sbin/mkfs.ext4 /usr/sbin/fw_printenv
  /usr/bin/Xvfb /usr/bin/xkbcomp /usr/lib/fastclock.so
)
# Libraries the updaters link that no program above needs.
libraries=(
  libdl.so.2 libpthread.so.0 librt.so.1 libstdc++.so.6 libatomic.so.1 libX11.so.6 libXext.so.6
  libXinerama.so.1 libfreetype.so.6 libasound.so.2 libcurl.so.4 libcrypto.so.1.0.0
)
# Files read at run time. cryptsetup loads OpenSSL's legacy provider to open
# LUKS1, and xkbcomp builds the default keymap of Xvfb from the xkb files.
files=(
  /etc/passwd /etc/group /etc/nsswitch.conf /etc/fstab /etc/mke2fs.conf
  /etc/ld.so.conf /etc/ld.so.conf.d $lib/ossl-modules/legacy.so /usr/lib/xorg/protocol.txt
  $xkb/compat $xkb/types $xkb/geometry/pc $xkb/keycodes/evdev $xkb/keycodes/aliases
  $xkb/rules/evdev $xkb/symbols/pc $xkb/symbols/us $xkb/symbols/inet $xkb/symbols/keypad
  $xkb/symbols/altwin $xkb/symbols/srvr_ctrl
)

# Copies a path, resolving the links in its directory so that /lib/x lands in
# usr/lib/x. A link brings its target, and a dynamic ELF file its libraries.
add() {
  local p deps d
  p=$(realpath "$(dirname "$1")")/$(basename "$1")
  if [ -e "$root$p" ] || [ -L "$root$p" ]; then return 0; fi
  cp -a --parents "$p" "$root"
  if [ -L "$p" ]; then add "$(realpath "$p")"; return 0; fi
  [ -f "$p" ] || return 0
  deps=$(ldd "$p" 2> /dev/null) || return 0
  if grep -q 'not found' <<< "$deps"; then echo "pack.sh: $p: $deps" >&2; exit 1; fi
  for d in $(awk '$2 == "=>" { print $3 } $1 ~ /^\// { print $1 }' <<< "$deps"); do add "$d"; done
}

mkdir -p "$root"/{dev,proc,sys,run,tmp,mnt,etc,root} "$root"/usr/{bin,sbin,lib} "$root"/var/lib/xkb
ln -s usr/bin "$root/bin"; ln -s usr/sbin "$root/sbin"; ln -s usr/lib "$root/lib"
ln -s /run "$root/var/run"; ln -s /run/lock "$root/var/lock"; ln -s ../proc/self/mounts "$root/etc/mtab"
chmod 1777 "$root/tmp"
for p in "${programs[@]}" "${files[@]}"; do add "$p"; done
for l in "${libraries[@]}"; do add "$lib/$l"; done
ln -s fw_printenv "$root/usr/sbin/fw_setenv"
# The update scripts use bash syntax under /bin/sh ("echo -ne").
ln -s bash "$root/usr/bin/sh"

install -m 755 /usr/local/bin/busybox "$root/usr/bin/busybox"
for a in $("$root/usr/bin/busybox" --list-full); do
  case $a in sbin/* | */sbin/*) t=usr/sbin/${a##*/} l=../bin/busybox ;; *) t=usr/bin/${a##*/} l=busybox ;; esac
  [ -e "$root/$t" ] || [ -L "$root/$t" ] || ln -s "$l" "$root/$t"
done

mkdir -p "$root/var/cache/ldconfig"
ldconfig -r "$root"
rm -rf "$root/var/cache"
