# syntax=docker/dockerfile:1
#
# Guest build for the emulated decks: Linux 6.6 LTS for the aarch64 virt
# machine. It runs natively on arm64 hosts.
#
# The build writes every guest artefact to /out/:
#   Image              - the kernel image (PL011 console, virtio built in)
#   modules/           - the out-of-tree kernel modules (.ko)
#   deck_shim.so       - the LD_PRELOAD shim (compatible with glibc 2.17)
#   subucom_forwarder_aarch64, subucom_live_aarch64, cfgd_aarch64,
#   pc_link_bridge_aarch64, devd_aarch64 - the static guest tools
#   dummy_drv.so       - the Xorg dummy video driver (ABI 24.0) for headless mode
#   bootstrap.cpio.gz  - the root file system of the install guest
#
# `guest/Makefile` holds the build flags for the guest user-space code. Two
# stages run it with different toolchains:
#   - builder (Alpine, musl gcc) builds the static tools (subucom_*, cfgd, ...),
#     the kernel and the modules.
#   - shim-builder (Ubuntu, glibc gcc) builds deck_shim.so, which must link
#     against glibc to be preloaded into EP122; `make abi-check` enforces this.

FROM arm64v8/alpine:3.19 AS builder

RUN apk add --no-cache \
    build-base \
    bc \
    flex \
    bison \
    perl \
    openssl-dev \
    lz4-dev \
    lz4-static \
    libdrm-dev \
    bash \
    wget \
    xz \
    git \
    file \
    python3 \
    rsync

# Clone Linux 6.6 LTS (shallow). The tag pins a point release so the build is
# reproducible; bump it to pick up security fixes.
ARG LINUX_TAG=v6.6.138
RUN git clone --depth=1 --branch ${LINUX_TAG} \
    https://git.kernel.org/pub/scm/linux/kernel/git/stable/linux.git \
    /kernel 2>&1 | tail -3

# Apply the kernel patches in guest/kernel-patches/: Pioneer's virtio_blk
# naming, a synthetic DSI-2 output for the jog LCD, a larger MIN_PERIOD_SIZE in
# the dummy sound driver, and the removal of the VERSION_1 guard in
# virtgpu_kms. When a patch no longer applies, the build stops here and the
# patch must be regenerated against the new kernel.
#
# The .config in the same directory is copied as is.
COPY guest/kernel-patches/ /tmp/kernel-patches/
RUN cp /tmp/kernel-patches/cdj3k-emu-kernel.config /kernel/.config && \
    cd /kernel && \
    for p in /tmp/kernel-patches/*.patch; do \
        echo "    [apply] $(basename $p)"; \
        git apply --check "$p" || { echo "FAIL: $p"; exit 1; }; \
        git apply "$p"; \
    done && \
    rm -rf /tmp/kernel-patches

RUN cd /kernel && make ARCH=arm64 olddefconfig 2>&1 | tail -3

RUN cd /kernel && make ARCH=arm64 -j$(nproc) Image 2>&1 | tail -5

# Prepare the kernel headers for the out-of-tree module builds.
RUN cd /kernel && make ARCH=arm64 -j$(nproc) modules_prepare 2>&1 | tail -3

# The kernel config has many =m drivers, and building them all only to get
# Module.symvers is too slow. The out-of-tree modules use only core kernel
# symbols (_printk, spinlocks, cdev/class, ALSA PCM) that every 6.x kernel has,
# and CONFIG_MODVERSIONS is off, so insmod does not check symbol CRCs.
# KBUILD_MODPOST_WARN turns the "undefined symbol" modpost errors into warnings
# so the build still produces usable .ko files.

# subucom_virt provides a virtual /dev/subucom_spi1.0 for the panel SPI link.
COPY guest/modules/subucom_virt/ /subucom_virt/
RUN cd /kernel && make ARCH=arm64 -j$(nproc) KBUILD_MODPOST_WARN=1 M=/subucom_virt modules

# virtio_snd is a custom virtio-sound PCM playback driver. It is built out of
# tree in place of the upstream driver, which the config disables (SND_VIRTIO=n).
COPY guest/modules/virtio_snd/ /virtio_snd/
RUN cd /kernel && make ARCH=arm64 -j$(nproc) KBUILD_MODPOST_WARN=1 M=/virtio_snd modules

# udev_usb1 provides /proc/udev_usb1, the USB event channel that EP122 reads
# and that the vanilla kernel lacks.
COPY guest/modules/udev_usb1/ /udev_usb1/
RUN cd /kernel && make ARCH=arm64 -j$(nproc) KBUILD_MODPOST_WARN=1 M=/udev_usb1 modules

# dummy_drv.so is the Xorg dummy video driver (ABI 24.0) for headless mode.
# Ubuntu 20.04 (focal) arm64 ships Xorg 1.20.9, whose ABI 24.0 matches Pioneer's
# Xorg 1.20.4. The package is fetched over HTTPS and its SHA-256 is checked, so
# a substituted package cannot reach the bundle.
ARG DUMMY_DRV_DEB_SHA256=866876b535aedba516f3495c0b8bdf57abf3e65cf4351e38a45789973081ceab
RUN wget -q \
        "https://ports.ubuntu.com/ubuntu-ports/pool/main/x/xserver-xorg-video-dummy/xserver-xorg-video-dummy_0.3.8-1build3_arm64.deb" \
         -O /tmp/dummy.deb && \
    echo "${DUMMY_DRV_DEB_SHA256}  /tmp/dummy.deb" | sha256sum -c - && \
    cd /tmp && mkdir -p dummy_extract && cd dummy_extract && \
    ar x /tmp/dummy.deb && \
    tar -xJf data.tar.xz ./usr/lib/xorg/modules/drivers/dummy_drv.so && \
    ls -la /tmp/dummy_extract/usr/lib/xorg/modules/drivers/dummy_drv.so

# Build the static guest tools through guest/Makefile so the flags stay in one
# place. Alpine arm64v8's plain `gcc` is the musl compiler, which builds fully
# static aarch64 binaries that do not depend on glibc.
COPY guest/ /tmp/guest/
RUN make -C /tmp/guest CC=gcc tools

# Collect everything except the shim into /out/. The shim is built in the
# glibc stage below because EP122, a Pioneer aarch64 binary linked against
# glibc 2.17, must be able to preload it. A musl-linked .so lists `libc.so`
# instead of `libc.so.6` in NEEDED, and the glibc dynamic linker refuses to
# load it.
RUN mkdir -p /out/modules && \
    cp /kernel/arch/arm64/boot/Image                                 /out/Image && \
    cp /subucom_virt/subucom_virt.ko                                 /out/modules/ && \
    cp /virtio_snd/virtio_snd.ko                                     /out/modules/ && \
    cp /udev_usb1/udev_usb1.ko                                       /out/modules/ && \
    cp /tmp/dummy_extract/usr/lib/xorg/modules/drivers/dummy_drv.so /out/ && \
    cp /tmp/guest/out/subucom_forwarder_aarch64                      /out/ && \
    cp /tmp/guest/out/subucom_live_aarch64                           /out/ && \
    cp /tmp/guest/out/cfgd_aarch64                                   /out/ && \
    cp /tmp/guest/out/pc_link_bridge_aarch64                         /out/ && \
    cp /tmp/guest/out/devd_aarch64                                   /out/ && \
    echo "=== /out/ ===" && ls -la /out/ && echo "=== /out/modules/ ===" && ls -la /out/modules/

# Build deck_shim.so against glibc 2.27 (Ubuntu 18.04) so that it can be
# preloaded into Pioneer's EP122 process, which uses glibc 2.17. A shim built
# with Alpine's musl gcc lists `libc.so` in NEEDED, and glibc's ld.so fails with
# `error while loading shared libraries: libc.so: cannot open shared object
# file`. This stage runs the same Makefile with a different toolchain.
FROM ubuntu:18.04 AS shim-builder
RUN apt-get update -qq && \
    apt-get install -y --no-install-recommends gcc g++ libc6-dev make file binutils && \
    rm -rf /var/lib/apt/lists/*
COPY guest/ /tmp/guest/
RUN make -C /tmp/guest CC=gcc shim
# Every process that apl_start.sh starts preloads the shim. abi-check verifies
# the glibc 2.17 ceiling, the libc flavour and that every NEEDED library exists
# on the deck; if any of these fails, the deck boots with no application. This
# is the last step with a real toolchain before the shim reaches a deck.
RUN make -C /tmp/guest CC=gcc abi-check

# ── Install guest ─────────────────────────────────────────────────────────────
# The firmware wizard installs a .UPD by running the firmware's own updater in
# a short-lived guest. bootstrap.cpio.gz is that guest's root file system. It
# stands in for a deck's recovery system: BusyBox for the shell tools, as on a
# deck, the glibc programs and libraries the updaters need, and
# guest/bootstrap/init as /init.
FROM arm64v8/ubuntu:22.04 AS bootstrap-tools
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential bison flex ca-certificates wget bzip2 perl libssl-dev && \
    rm -rf /var/lib/apt/lists/*
RUN mkdir -p /out
# U-Boot's fw_printenv and fw_setenv, which read the environment from a whole
# eMMC device. libubootenv's tools in Ubuntu do not.
ARG UBOOT_TAG=v2023.04
ARG UBOOT_SHA256=98ccc5ea7e0f708b7e66a0060ecf1f7f9914d8b31d9d7ad2552027bd0aa848f2
RUN wget -q -O /tmp/u-boot.tar.gz https://github.com/u-boot/u-boot/archive/refs/tags/${UBOOT_TAG}.tar.gz && \
    echo "${UBOOT_SHA256}  /tmp/u-boot.tar.gz" | sha256sum -c - && \
    tar xzf /tmp/u-boot.tar.gz -C /tmp && cd /tmp/u-boot-* && \
    make tools-only_defconfig > /dev/null && make -j"$(nproc)" envtools > /dev/null && \
    install -m 755 tools/env/fw_printenv /out/fw_printenv
# BusyBox, which provides the shell tools on a deck. Its tar unpacks the
# gzipped tar the updaters pipe into "tar -xf -", which GNU tar refuses.
ARG BUSYBOX_TAG=1_36_1
ARG BUSYBOX_SHA256=ea5494846c51d946e5e801d1c099b438f683af8147e0be24ca4001073143110f
RUN wget -q -O /tmp/busybox.tar.gz https://github.com/mirror/busybox/archive/refs/tags/${BUSYBOX_TAG}.tar.gz && \
    echo "${BUSYBOX_SHA256}  /tmp/busybox.tar.gz" | sha256sum -c - && \
    tar xzf /tmp/busybox.tar.gz -C /tmp && cd /tmp/busybox-* && \
    make defconfig > /dev/null && sed -i 's/^# CONFIG_STATIC is not set/CONFIG_STATIC=y/' .config && \
    make -j"$(nproc)" > /dev/null && install -m 755 busybox /out/busybox
# libcrypto.so.1.0.0, which the CDJ-3000 3.64 updater links.
ARG OPENSSL_TAG=OpenSSL_1_0_2u
ARG OPENSSL_SHA256=82fa58e3f273c53128c6fe7e3635ec8cda1319a10ce1ad50a987c3df0deeef05
RUN wget -q -O /tmp/openssl.tar.gz https://github.com/openssl/openssl/archive/refs/tags/${OPENSSL_TAG}.tar.gz && \
    echo "${OPENSSL_SHA256}  /tmp/openssl.tar.gz" | sha256sum -c - && \
    tar xzf /tmp/openssl.tar.gz -C /tmp && cd /tmp/openssl-* && \
    ./config shared no-ssl2 no-ssl3 > /dev/null && make depend > /dev/null && \
    make -j"$(nproc)" build_libs > /dev/null && \
    install -m 755 libcrypto.so.1.0.0 /out/
# fastclock.so, which runs the Updater's clocks faster (guest/bootstrap/fastclock.c).
COPY guest/bootstrap/fastclock.c /tmp/fastclock.c
RUN gcc -O2 -Wall -Wextra -shared -fPIC -o /out/fastclock.so /tmp/fastclock.c -ldl

# The packages the updaters need: glibc 2.29 or later, X11 for their progress
# screen (Xvfb), ALSA, and curl on the CDJ-1500X. cryptsetup must be older than
# 2.5: the updaters add a passphrase with "luksAddKey" reading from /dev/stdin,
# and 2.5 changed how it consumes that input. guest/bootstrap/pack.sh copies
# what the guest runs out of this stage into /rootfs.
FROM arm64v8/ubuntu:22.04 AS bootstrap
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    bash util-linux mount procps cryptsetup-bin e2fsprogs \
    libstdc++6 libatomic1 libx11-6 libxext6 libfreetype6 libxinerama1 libasound2 libcurl4 xvfb && \
    rm -rf /var/lib/apt/lists/*
COPY --from=bootstrap-tools /out/fw_printenv /usr/sbin/fw_printenv
COPY --from=bootstrap-tools /out/busybox /usr/local/bin/busybox
COPY --from=bootstrap-tools /out/libcrypto.so.1.0.0 /usr/lib/aarch64-linux-gnu/
COPY --from=bootstrap-tools /out/fastclock.so /usr/lib/fastclock.so
COPY guest/bootstrap/pack.sh /tmp/pack.sh
RUN bash /tmp/pack.sh /rootfs
COPY --chmod=755 guest/bootstrap/init /rootfs/init

FROM arm64v8/ubuntu:22.04 AS bootstrap-pack
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends cpio && \
    rm -rf /var/lib/apt/lists/*
COPY --from=bootstrap /rootfs/ /rootfs/
RUN cd /rootfs && find . -mindepth 1 | LC_ALL=C sort | cpio -o -H newc -R 0:0 --quiet | gzip -9n > /bootstrap.cpio.gz

FROM scratch AS artifacts
COPY --from=builder      /out/                         /
COPY --from=shim-builder /tmp/guest/out/deck_shim.so  /deck_shim.so
COPY --from=bootstrap-pack /bootstrap.cpio.gz          /bootstrap.cpio.gz
