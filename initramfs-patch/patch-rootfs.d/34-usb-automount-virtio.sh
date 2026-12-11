#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Patch 34: keep the deck's own auto-mount off the emulated USB slot.
#
# 98-local.rules runs device-mount.sh for every sd[a-f] disk and partition.
# The XDJ-AZ's device-mount.sh treats any such device as USB:
#   - it mounts the slot with exfat-fuse, alongside usb-external-attach.sh;
#   - it runs rm -rf on /media/usb/sdb1 before it mounts, which deletes the
#     drive's files when usb-external-attach.sh has mounted it in between;
#   - it writes "formatusb" to /proc/udev_usbctn1 when blkid finds no file
#     system, such as on the one-sector placeholder of an empty slot, and the
#     app shows the FORMAT USB caution.
# The slot is a virtio-blk disk (/dev/sdb) that usb-external-attach.sh mounts,
# so this patch makes 98-local.rules skip virtio disks.
set -eu
: "${ROOTFS:?ROOTFS must be set by dispatcher}"
: "${APP_SLUG:?APP_SLUG must be set by dispatcher}"

if [ "$APP_SLUG" != xdjaz ]; then
    echo "  [34] not an XDJ-AZ; 98-local.rules left as shipped"
    exit 0
fi

RULES="$ROOTFS/etc/udev/rules.d/98-local.rules"
ADDED='KERNEL=="sd[a-h]*", DEVPATH=="*/virtio*", GOTO="auto_mount_end"'

if [ ! -f "$RULES" ]; then
    echo "  [34] 98-local.rules is not present; skipping"
    exit 0
fi
if grep -qF 'DEVPATH=="*/virtio*"' "$RULES"; then
    echo "  [34] already skips virtio disks"
    exit 0
fi
if ! grep -qF 'LABEL="auto_mount_end"' "$RULES"; then
    echo "  [34] WARNING: auto_mount_end was not found; the rules are left as shipped" >&2
    exit 0
fi

{ echo "$ADDED"; cat "$RULES"; } > "$RULES.new" && mv "$RULES.new" "$RULES"

echo "  [34] 98-local.rules skips virtio disks"
