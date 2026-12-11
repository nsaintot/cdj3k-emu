/* SPDX-License-Identifier: GPL-2.0 OR MIT */
/*
 * xdjaz_frame.h - the XDJ-AZ's panel frame sizes, shared by subucom_virt,
 * deck_shim and the subucom tools (crates/cdj3k-emu-panel/src/xdjaz.rs).
 *
 * The file sits next to subucom_virt.c because the module builds from its
 * own directory alone.
 */
#ifndef XDJAZ_FRAME_H
#define XDJAZ_FRAME_H

/* The four SPI buses: erp, deck 2, mixer, deck 1. */
#define XDJAZ_BUSES       4
/* The bytes of a bus frame that the panel fills. */
#define XDJAZ_PAYLOAD_LEN 128
/* One bus frame as the app reads it, the payload padded. */
#define XDJAZ_BUS_LEN     152
/* The four bus frames in slot order, as /dev/subucom_ctrl carries them. */
#define XDJAZ_FRAME_LEN   (XDJAZ_BUSES * XDJAZ_BUS_LEN)

#endif
