// SPDX-License-Identifier: GPL-2.0
/*
 * subucom_virt.c - a virtual subucom_spi character device for cdj3k-emu.
 *
 * Creates /dev/subucom_spi1.0, or /dev/subucom_spi3.0 for model=cdj1500x
 * (the node that the CDJ-1500X's app opens), under class "subucom_virt_class"
 * with a dynamic major and minor 0. For model=xdjaz it creates the XDJ-AZ's
 * four bus nodes instead: /dev/subucom_spi1.0 at minor 0, and
 * /dev/subucom_spi2.0, spi3.0 and spi5.0 at minors 2 to 4.
 *
 * Also creates /dev/subucom_ctrl (minor 1) for the host. Writing 64 bytes to
 * it injects a MISO frame, which the next read() of spi1.0 delivers. Reading
 * 64 bytes from it returns the latest LED frame that EP122 wrote. On the
 * XDJ-AZ both directions carry 608 bytes; see "XDJ-AZ" below.
 *
 * Ioctls on the sub-CPU device:
 *   | Code       | Name                | Effect                                   |
 *   |------------|---------------------|------------------------------------------|
 *   | 0x80027003 | TIMER_STATUS_READ   | returns the u16 timer_status (default 0) |
 *   | 0x40027003 | TIMER_STATUS_WRITE  | sets timer_status                        |
 *   | 0x80017001 | BITS_PER_WORD_READ  | returns the u8 bits_per_word (default 8) |
 *   | 0x40017001 | BITS_PER_WORD_WRITE | sets bits_per_word                       |
 *   | 0x40107000 | MOSI_TRANSFER       | EP122 sends a 16-byte MOSI command       |
 *   | 0x80047004 | RX_BYTES_READ       | returns the u32 rx frame size (64)       |
 *   | 0x40047004 | RX_BYTES_WRITE      | sets the rx frame size                   |
 *   | 0x80047002 | INTERVAL_READ       | returns the u32 interval in µs (1176)    |
 *   | 0x40047002 | INTERVAL_WRITE      | sets the interval                        |
 *
 * Each XDJ-AZ bus keeps its own values, and its rx frame size starts at 152.
 *
 * A read() on spi1.0 waits for the next MISO frame (about 850 Hz) and returns
 * 64 bytes. If the host injected a frame through ctrl, that frame is
 * returned; otherwise the idle frame is.
 *
 * A write() on spi1.0 is a reset request from subucom_reset. When the file
 * that received a valid reset frame is closed, the guest reboots, the way the
 * sub-CPU resets the SoC on a real deck.
 *
 * The real device:
 *   SPI: ff1d0000.spi, bus 1 CS0, 3.2 MHz, mode 3 (CPOL=1, CPHA=1)
 *   Device class: subucom_spiclass
 *   Major: 246, minor: 0
 *   Module parameters: DEFtmstat=0, txmulti=1, txpart=1, SZbufsize=1036
 */

#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/fs.h>
#include <linux/cdev.h>
#include <linux/device.h>
#include <linux/uaccess.h>
#include <linux/slab.h>
#include <linux/string.h>  /* strcmp */
#include <linux/wait.h>
#include <linux/spinlock.h>
#include <linux/delay.h>
#include <linux/sched.h>   /* schedule_timeout_interruptible */
#include <linux/poll.h>    /* poll_table, POLLIN, POLLRDNORM */
#include <linux/version.h>
#include <linux/reboot.h>  /* orderly_reboot */

#include "xdjaz_frame.h"

#define DRV_NAME        "subucom_virt"
#define SPI_DEV_NAME    "subucom_spi1.0"
#define SPI_DEV_NAME_1500X "subucom_spi3.0"
/* The offset of the CDJ-1500X's frame CRC, which covers the bytes before it. */
#define MISO_CRC_1500X  24
#define CTRL_DEV_NAME   "subucom_ctrl"
#define CLASS_NAME      "subucom_virt_class"

/* alloc_chrdev_region picks a free major at load time. */
static int subucom_major;
#define MINOR_SPI       0
#define MINOR_CTRL      1
/* The XDJ-AZ's buses after the first one (spi2.0, spi3.0, spi5.0). */
#define MINOR_AZ_BUS    2
#define NDEVS           5

/* Frame sizes and the polling interval. */
#define MISO_SIZE       64
#define MOSI_CMD_SIZE   16  /* ioctl arg: {uint32 magic, uint32 size, uint64 data_ptr} */
#define LED_FRAME_SIZE  64  /* the LED payload that data_ptr points to */
#define INTERVAL_US     1176   /* about 850 Hz */

/* The layout of the 16-byte MOSI ioctl argument. */
struct mosi_cmd {
    u32 magic;    /* 0x01000000 */
    u32 size;     /* byte count at data_ptr, at most LED_FRAME_SIZE */
    u64 data_ptr; /* userspace VA of the LED frame */
} __packed;

/* Ioctl codes */
#define IOCTL_TIMER_STATUS_READ   0x80027003u
#define IOCTL_TIMER_STATUS_WRITE  0x40027003u
#define IOCTL_BITS_PER_WORD_READ  0x80017001u
#define IOCTL_BITS_PER_WORD_WRITE 0x40017001u
#define IOCTL_MOSI_TRANSFER       0x40107000u
#define IOCTL_RX_BYTES_READ       0x80047004u
#define IOCTL_RX_BYTES_WRITE      0x40047004u
#define IOCTL_INTERVAL_READ       0x80047002u
#define IOCTL_INTERVAL_WRITE      0x40047002u

/* The CDJ-3000 idle MISO frame. */
static const u8 miso_idle[MISO_SIZE] = {
    /* b00-b03: header; b04: direction rocker (0x03 is forward) */
    0x00, 0x00, 0x01, 0x04, 0x03,
    /* b05-b11: button bitmasks */
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    /* b12-b15: device state and rotary encoder (idle values) */
    0x81, 0x00, 0xff, 0xff,
    /* b16-b19: LCD touch */
    0x00, 0x00, 0x00, 0x00,
    /* b20-b21: unknown */
    0x00, 0x7f,
    /* b22-b25: tempo slider and vinyl */
    0x50, 0x7f, 0x00, 0x00,
    /* b26-b31: jog wheel (position 0xffff, velocity 0xffff, touch 0x00) */
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00,
    /* b32-b43: cap sensor baseline */
    0x51, 0x01,
    0xd5, 0xd6, 0xd6, 0xd5, 0xd5, 0xd6, 0xd6, 0xd5, 0xd5, 0xd6,
    /* b44-b61: padding */
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00,
    /* b62-b63: crc16-x25 */
    0x00, 0x00,
};

/* ------------------------------------------------------------------ */
/* XDJ-AZ                                                             */
/*                                                                    */
/* The XDJ-AZ's panel reaches the app over four SPI buses. Each bus   */
/* carries a 128-byte frame with a CRC-16/X-25 over the bytes before  */
/* the CRC, little-endian. The app reads 128 bytes from the erp and   */
/* mixer buses and 152 from the deck buses. The control socket        */
/* carries the four bus frames in slot order, 152 bytes each, in both */
/* directions (crates/cdj3k-emu-panel/src/xdjaz.rs):                  */
/*                                                                    */
/*   | Slot | Node           | Carries                  | CRC at |    */
/*   |------|----------------|--------------------------|--------|    */
/*   | 0    | subucom_spi1.0 | erp: buttons, pads       | 28     |    */
/*   | 1    | subucom_spi2.0 | deck 2: jog, tempo       | 38     |    */
/*   | 2    | subucom_spi3.0 | mixer                    | 96     |    */
/*   | 3    | subucom_spi5.0 | deck 1: jog, tempo       | 38     |    */
/*                                                                    */
/* A host frame replaces all four buses, and each read() re-stamps    */
/* its bus CRC. The erp slot's padding after its 128 bytes carries    */
/* the emulator's touch words and power flag. The module serves it    */
/* unchanged; deck_shim.so reads the whole frame, takes the touch     */
/* from it and gives the app the bytes it asked for. Each             */
/* MOSI_TRANSFER is kept per bus, zero-padded to 152 bytes. A write   */
/* that changes its bus queues a copy of all four buses in slot       */
/* order, and each ctrl read returns the oldest copy. The deck buses  */
/* carry the jog displays' artwork in pieces, each with its own       */
/* sequence number, so the host sees every piece.                     */
/*                                                                    */
/* The app reads the four buses in turn on one thread. A read sleeps  */
/* only until its file's next due time, one interval after that       */
/* file's last read, so the app's round of four takes one interval    */
/* and another reader does not slow it.                               */
/* ------------------------------------------------------------------ */

#define AZ_ERP          0

static const char *const az_bus_names[XDJAZ_BUSES] = {
    "subucom_spi1.0", "subucom_spi2.0", "subucom_spi3.0", "subucom_spi5.0",
};
static const u8 az_crc_at[XDJAZ_BUSES] = { 28, 38, 96, 38 };

/* The buses at rest, the same as the IDLE frame in xdjaz.rs. Their CRCs are
 * stamped on every read. */
static const u8 az_idle[XDJAZ_BUSES][XDJAZ_BUS_LEN] = {
    {
        0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x00, 0x00, 0x39, 0x48,
    },
    {
        0x02, 0x01, 0x00, 0x00, 0x00, 0x00, 0x53, 0x00, 0x00, 0x00, 0x00, 0x00,
        0xff, 0xff, 0x00, 0x00, 0x75, 0x02, 0x06, 0x02, 0xcd, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x26, 0x01,
    },
    {
        0x03, 0x01, 0x02, 0x01, 0x01, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x7c, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00,
        0x7b, 0x80, 0x80, 0x80, 0x40, 0x7b, 0x80, 0x80, 0x80, 0x00, 0x80, 0x80,
        0x80, 0x80, 0xc0, 0x80, 0x80, 0x80, 0x80, 0x00, 0x00, 0x80, 0x80, 0x80,
        0x00, 0x80, 0x80, 0x80, 0x80, 0x00, 0x80, 0x80, 0x80, 0x2a, 0x02, 0xff,
        0x00, 0x80, 0x00, 0xc0, 0x80, 0x79, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x01, 0x00, 0x0a, 0x00, 0xb0, 0x04, 0xf4, 0x01, 0x00, 0x58, 0x00, 0x00,
        0x52, 0x11,
    },
    {
        0x02, 0x01, 0x00, 0x00, 0x00, 0x00, 0x44, 0x00, 0x00, 0x00, 0x68, 0x00,
        0xff, 0xff, 0x00, 0x00, 0x46, 0x02, 0x05, 0x02, 0xc2, 0x00, 0x69, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x8e, 0x86,
    },
};

/* ------------------------------------------------------------------ */
/* Global state                                                         */
/* ------------------------------------------------------------------ */

static struct class  *subucom_class;
static struct cdev    subucom_cdev[NDEVS];
static struct device *subucom_dev[NDEVS];

/* CRC-16/X-25: poly 0x8408 (reflected 0x1021), init 0xFFFF, final XOR 0xFFFF.
 * The 64-byte frames carry it over the first 62 bytes, stored LE in b62-b63. */
static u16 crc16_x25(const u8 *data, int n)
{
    u16 crc = 0xFFFF;
    int i, b;
    for (i = 0; i < n; i++) {
        crc ^= data[i];
        for (b = 0; b < 8; b++)
            crc = (crc & 1) ? (crc >> 1) ^ 0x8408u : crc >> 1;
    }
    return crc ^ 0xFFFF;
}

/* MISO state. spi_read() sleeps for interval_us in the caller's context and
 * then delivers the frame. Do not use an hrtimer here: its wake-up races with
 * wait_event under QEMU with HVF. */
static DEFINE_SPINLOCK(miso_lock);
static u8 inject_pending[MISO_SIZE];
static int has_inject;   /* 1 when inject_pending (az_inject on the XDJ-AZ) is valid */
static u8 az_inject[XDJAZ_BUSES][XDJAZ_BUS_LEN];

/* MOSI: EP122 writes LED frames through the MOSI_TRANSFER ioctl. mosi_frame
 * holds the last 64-byte LED payload, copied from the command's data_ptr. */
static DEFINE_SPINLOCK(mosi_lock);
static u8 mosi_frame[LED_FRAME_SIZE];
static u8 az_mosi[XDJAZ_BUSES][XDJAZ_BUS_LEN];
static int mosi_fresh;   /* 1 when an unread LED frame is available */
/* The XDJ-AZ's queued copies of az_mosi, oldest at az_queue_head. When the
 * queue is full, a new copy replaces the oldest. */
#define AZ_QUEUE_LEN    128
static u8 az_queue[AZ_QUEUE_LEN][XDJAZ_FRAME_LEN];
static unsigned int az_queue_head;
static unsigned int az_queue_count;
static wait_queue_head_t mosi_wq;

/* Parameters that the ioctls read and set, one set per bus. Single-bus
 * models use index 0. */
static u16 timer_status[XDJAZ_BUSES];
static u8  bits_per_word[XDJAZ_BUSES] = { 8, 8, 8, 8 };
static u32 rx_bytes[XDJAZ_BUSES]      = { MISO_SIZE, MISO_SIZE, MISO_SIZE, MISO_SIZE };
static u32 interval_us[XDJAZ_BUSES]   = { INTERVAL_US, INTERVAL_US, INTERVAL_US, INTERVAL_US };

/* ------------------------------------------------------------------ */
/* Model                                                              */
/*                                                                    */
/* model=cdj3k (CDJ-3000, default), cdj3kx (CDJ-3000X), cdj1500x      */
/* (CDJ-1500X) or xdjaz (XDJ-AZ). The CDJ-3000X's sub-CPU frame is    */
/* the CDJ-3000 frame shifted by 4 bytes, after a u16 format version, */
/* which the app requires to be non-zero, and 2 pad bytes. The bit    */
/* that is the SD-cover switch on the CDJ-3000 (bit 0 of byte 16 in   */
/* the shifted frame) is a button on the CDJ-3000X. The CDJ-1500X's   */
/* frame is 32 bytes long: a format version at byte 0, which must be  */
/* non-zero, data up to byte 23, and the CRC at bytes 24-25. Its idle */
/* frame is all zeros apart from the version.                         */
/* ------------------------------------------------------------------ */

static char *model = "cdj3k";
module_param(model, charp, 0444);
MODULE_PARM_DESC(model,
                 "The player: cdj3k for the CDJ-3000 (default), cdj3kx for the CDJ-3000X, "
                 "cdj1500x for the CDJ-1500X, xdjaz for the XDJ-AZ");

/* Resolved once at init; the parameter is read-only afterwards. */
static bool model_is_x;
static bool model_is_1500x;
static bool model_is_az;

/* The sub-CPU device node that the loaded model's app opens. */
static const char *spi_dev_name(void)
{
    return model_is_1500x ? SPI_DEV_NAME_1500X : SPI_DEV_NAME;
}

/* The bus that a sub-CPU node serves: 0 for the node at MINOR_SPI, and on
 * the XDJ-AZ 1 to 3 for the nodes from MINOR_AZ_BUS. */
static int spi_bus(struct file *filp)
{
    unsigned int minor = iminor(file_inode(filp));

    return minor >= MINOR_AZ_BUS ? (int)(minor - MINOR_AZ_BUS) + 1 : 0;
}

/* The idle frame of the loaded model, derived from miso_idle at init. */
static u8 miso_idle_model[MISO_SIZE];

/* ------------------------------------------------------------------ */
/* Testmode boot injection                                            */
/*                                                                    */
/* inject_testmode=1 holds the service-mode combo from load, so       */
/* subucom_read sees it during boot. The combo is BTN_TEMPO_RANGE and */
/* BTN_CALL_PREV on the CDJ-3000 (byte 6 0x04, byte 8 0x08), byte 10  */
/* 0x04 and byte 12 0x01 on the CDJ-3000X, SHIFT and HOT CUE B on the */
/* CDJ-1500X (byte 17 0x01, byte 18 0x40), and erp byte 16 0x01 and   */
/* byte 17 0x20 on the XDJ-AZ. subucom_read compares whole bytes. The */
/* combo is ORed into every frame that spi_read delivers (the erp     */
/* frame on the XDJ-AZ), idle or injected, so host writes do not      */
/* cancel it. The app's first MOSI_TRANSFER releases it:              */
/* pre-setting.sh runs subucom_read, which sends no MOSI, before the  */
/* app starts.                                                        */
/* ------------------------------------------------------------------ */

static int inject_testmode;
module_param(inject_testmode, int, 0444);
MODULE_PARM_DESC(inject_testmode,
                 "Hold the testmode buttons from loading until the first LED frame (0 off, 1 on)");

/* The combo bytes and masks of the loaded model, which init sets. */
static u8 testmode_byte[2];
static u8 testmode_mask[2];
static int testmode_held;   /* 1 while the combo is ORed into every frame */

/* Stop ORing the combo into the MISO frames. */
static void testmode_release(void)
{
    unsigned long flags;
    int was_held;

    spin_lock_irqsave(&miso_lock, flags);
    was_held = testmode_held;
    testmode_held = 0;
    spin_unlock_irqrestore(&miso_lock, flags);
    if (was_held)
        pr_info("%s: released the testmode combo on the first LED frame\n", DRV_NAME);
}

/* Copy to or from user space; return -EFAULT when the copy fails. */
static inline int xput_bytes(void __user *dst, const u8 *src, size_t n)
{
    return copy_to_user(dst, src, n) ? -EFAULT : 0;
}

static inline int xget_bytes(u8 *dst, const void __user *src, size_t n)
{
    return copy_from_user(dst, src, n) ? -EFAULT : 0;
}

/* ------------------------------------------------------------------ */
/* spi1.0 file operations                                             */
/* ------------------------------------------------------------------ */

/* Per open file of a sub-CPU node. The XDJ-AZ paces each file on its own,
 * so a second reader such as subucom_live does not delay the app's reads. */
struct spi_file {
    unsigned long due;   /* XDJ-AZ: when the next read is due, in jiffies */
    bool reset;          /* a valid reset frame was written */
};

static int spi_open(struct inode *inode, struct file *filp)
{
    struct spi_file *sf = kzalloc(sizeof(*sf), GFP_KERNEL);

    if (!sf)
        return -ENOMEM;
    sf->due = jiffies;
    filp->private_data = sf;
    return 0;
}

static int spi_release(struct inode *inode, struct file *filp)
{
    struct spi_file *sf = filp->private_data;
    bool reset = sf->reset;

    kfree(sf);
    if (reset) {
        pr_info(DRV_NAME ": the sub-CPU received a reset request; rebooting\n");
        orderly_reboot();
    }
    return 0;
}

/* subucom_reset writes 64-byte frames with a CRC-16/X-25 over the first 62
 * bytes, little-endian in the last two. The app sends its LED frames through
 * MOSI_TRANSFER and never calls write(), so any valid frame here is a reset
 * request. spi_release() acts on it once subucom_reset closes the file, after
 * its last frame. */
static ssize_t spi_write(struct file *filp, const char __user *buf,
                         size_t len, loff_t *off)
{
    u8 frame[MISO_SIZE];
    u16 crc;

    if (len != MISO_SIZE)
        return -EINVAL;
    if (xget_bytes(frame, buf, MISO_SIZE))
        return -EFAULT;
    crc = crc16_x25(frame, 62);
    if (frame[62] != (u8)(crc & 0xFF) || frame[63] != (u8)(crc >> 8))
        return -EINVAL;
    ((struct spi_file *)filp->private_data)->reset = true;
    return (ssize_t)len;
}

/* Deliver the latest frame of one XDJ-AZ bus: the host's, or the idle frame
 * before the host has sent one, with its CRC stamped. A read of up to 152
 * bytes gets that many. */
static ssize_t az_spi_read(struct file *filp, char __user *buf, size_t count)
{
    struct spi_file *sf = filp->private_data;
    int bus = spi_bus(filp);
    unsigned long flags;
    u8 frame[XDJAZ_BUS_LEN];
    u8 at = az_crc_at[bus];
    u16 crc;
    size_t n;
    unsigned long now = jiffies;

    if (time_before(now, sf->due)) {
        if (schedule_timeout_interruptible(sf->due - now))
            return -ERESTARTSYS;
        now = jiffies;
    }
    sf->due = now + max(usecs_to_jiffies(interval_us[bus]), 1UL);

    spin_lock_irqsave(&miso_lock, flags);
    memcpy(frame, has_inject ? az_inject[bus] : az_idle[bus], XDJAZ_BUS_LEN);
    if (bus == AZ_ERP && testmode_held) {
        frame[testmode_byte[0]] |= testmode_mask[0];
        frame[testmode_byte[1]] |= testmode_mask[1];
    }
    spin_unlock_irqrestore(&miso_lock, flags);

    crc = crc16_x25(frame, at);
    frame[at] = (u8)(crc & 0xFF);
    frame[at + 1] = (u8)(crc >> 8);

    n = min(count, (size_t)XDJAZ_BUS_LEN);
    if (xput_bytes(buf, frame, n))
        return -EFAULT;

    return (ssize_t)n;
}

static ssize_t spi_read(struct file *filp, char __user *buf,
                         size_t count, loff_t *ppos)
{
    unsigned long flags;
    u8 frame[MISO_SIZE];
    size_t n;

    if (model_is_az)
        return az_spi_read(filp, buf, count);

    /* Throttle to about 850 Hz in the caller's context.
     * schedule_timeout_interruptible() returns early when a signal is
     * pending. */
    if (schedule_timeout_interruptible(usecs_to_jiffies(interval_us[0]) + 1))
        return -ERESTARTSYS;

    /* Build the MISO frame from the injected or idle frame, then stamp its
     * CRC-16/X-25. */
    spin_lock_irqsave(&miso_lock, flags);
    if (has_inject) {
        memcpy(frame, inject_pending, MISO_SIZE);
        /* has_inject stays 1: the injected frame stays in effect until
         * ctrl_write() replaces it, for example with the idle frame when a
         * button is released. */
    } else {
        memcpy(frame, miso_idle_model, MISO_SIZE);
    }
    if (testmode_held) {
        frame[testmode_byte[0]] |= testmode_mask[0];
        frame[testmode_byte[1]] |= testmode_mask[1];
    }
    spin_unlock_irqrestore(&miso_lock, flags);

    if (model_is_1500x) {
        /* CRC-16/X-25 over bytes 0-23, stored big-endian at bytes 24-25. */
        u16 crc = crc16_x25(frame, MISO_CRC_1500X);
        frame[MISO_CRC_1500X] = (u8)(crc >> 8);
        frame[MISO_CRC_1500X + 1] = (u8)(crc & 0xFF);
    } else {
        u16 crc = crc16_x25(frame, 62);
        frame[62] = (u8)(crc & 0xFF);
        frame[63] = (u8)(crc >> 8);
    }

    n = min(count, (size_t)MISO_SIZE);
    if (xput_bytes(buf, frame, n))
        return -EFAULT;

    return (ssize_t)n;
}

/* Store an XDJ-AZ bus write and, if it changed the bus, queue a copy of all
 * four buses. The caller holds mosi_lock. */
static void az_queue_write(int bus, const u8 *led)
{
    unsigned int slot;

    if (!memcmp(az_mosi[bus], led, XDJAZ_BUS_LEN))
        return;
    memcpy(az_mosi[bus], led, XDJAZ_BUS_LEN);
    if (az_queue_count == AZ_QUEUE_LEN) {
        az_queue_head = (az_queue_head + 1) % AZ_QUEUE_LEN;
        az_queue_count--;
    }
    slot = (az_queue_head + az_queue_count) % AZ_QUEUE_LEN;
    memcpy(az_queue[slot], az_mosi, XDJAZ_FRAME_LEN);
    az_queue_count++;
}

static long spi_ioctl(struct file *filp, unsigned int cmd, unsigned long arg)
{
    int bus = spi_bus(filp);

    switch (cmd) {

    case IOCTL_TIMER_STATUS_READ:
        return xput_bytes((void __user *)arg, (u8 *)&timer_status[bus], sizeof(timer_status[bus]));

    case IOCTL_TIMER_STATUS_WRITE:
        return xget_bytes((u8 *)&timer_status[bus], (const void __user *)arg,
                          sizeof(timer_status[bus]));

    case IOCTL_BITS_PER_WORD_READ:
        return xput_bytes((void __user *)arg, &bits_per_word[bus], sizeof(bits_per_word[bus]));

    case IOCTL_BITS_PER_WORD_WRITE:
        return xget_bytes(&bits_per_word[bus], (const void __user *)arg,
                          sizeof(bits_per_word[bus]));

    case IOCTL_MOSI_TRANSFER: {
        /* EP122 sends a 16-byte command {magic 0x01000000, size, data_ptr}.
         * data_ptr is a user-space address of the LED frame, which is copied
         * here. An XDJ-AZ bus keeps up to 152 bytes. */
        struct mosi_cmd cmd;
        u8 led[XDJAZ_BUS_LEN];
        u32 cap = model_is_az ? XDJAZ_BUS_LEN : LED_FRAME_SIZE;
        u32 copy_size;
        unsigned long flags;

        if (xget_bytes((u8 *)&cmd, (const void __user *)arg, MOSI_CMD_SIZE))
            return -EFAULT;

        copy_size = min_t(u32, cmd.size, cap);
        if (copy_size == 0)
            return 0;

        memset(led, 0, cap);
        if (xget_bytes(led, (const void __user *)(uintptr_t)cmd.data_ptr, copy_size))
            return -EFAULT;

        spin_lock_irqsave(&mosi_lock, flags);
        if (model_is_az)
            az_queue_write(bus, led);
        else
            memcpy(mosi_frame, led, cap);
        mosi_fresh = model_is_az ? az_queue_count > 0 : 1;
        spin_unlock_irqrestore(&mosi_lock, flags);
        wake_up_interruptible(&mosi_wq);
        testmode_release();
        return 0;
    }

    case IOCTL_RX_BYTES_READ:
        return xput_bytes((void __user *)arg, (u8 *)&rx_bytes[bus], sizeof(rx_bytes[bus]));

    case IOCTL_RX_BYTES_WRITE:
        return xget_bytes((u8 *)&rx_bytes[bus], (const void __user *)arg, sizeof(rx_bytes[bus]));

    case IOCTL_INTERVAL_READ:
        return xput_bytes((void __user *)arg, (u8 *)&interval_us[bus], sizeof(interval_us[bus]));

    case IOCTL_INTERVAL_WRITE:
        return xget_bytes((u8 *)&interval_us[bus], (const void __user *)arg,
                          sizeof(interval_us[bus]));

    default:
        return -ENOTTY;
    }
}

/* spi_read() always delivers a frame after a short sleep (about 1.2 ms), so
 * the fd is always readable; EP122's read() calls set the 850 Hz pace.
 * Returning POLLIN unconditionally lets epoll_ctl() succeed, so EP122's event
 * loop can watch this fd. */
static unsigned int spi_poll(struct file *filp, poll_table *wait)
{
    return POLLIN | POLLRDNORM;
}

static const struct file_operations spi_fops = {
    .owner          = THIS_MODULE,
    .open           = spi_open,
    .release        = spi_release,
    .read           = spi_read,
    .write          = spi_write,
    .poll           = spi_poll,
    .unlocked_ioctl = spi_ioctl,
};

/* ------------------------------------------------------------------ */
/* ctrl file operations (/dev/subucom_ctrl)                           */
/* ------------------------------------------------------------------ */

static int ctrl_open(struct inode *inode, struct file *filp)
{
    return 0;
}

static int ctrl_release(struct inode *inode, struct file *filp)
{
    return 0;
}

/* A 608-byte write sets all four XDJ-AZ buses, padding included. */
static ssize_t az_ctrl_write(const char __user *buf, size_t count)
{
    unsigned long flags;
    u8 tmp[XDJAZ_FRAME_LEN];

    if (count < XDJAZ_FRAME_LEN)
        return -EINVAL;
    if (xget_bytes(tmp, buf, XDJAZ_FRAME_LEN))
        return -EFAULT;
    spin_lock_irqsave(&miso_lock, flags);
    memcpy(az_inject, tmp, XDJAZ_FRAME_LEN);
    has_inject = 1;
    spin_unlock_irqrestore(&miso_lock, flags);

    return XDJAZ_FRAME_LEN;
}

/* A 64-byte write injects a MISO frame, which stays in effect until the next
 * write. A zero-byte write clears the injected frame, so reads return the
 * idle frame again. */
static ssize_t ctrl_write(struct file *filp, const char __user *buf,
                           size_t count, loff_t *ppos)
{
    unsigned long flags;

    if (count == 0) {
        spin_lock_irqsave(&miso_lock, flags);
        has_inject = 0;
        spin_unlock_irqrestore(&miso_lock, flags);
        return 0;
    }

    if (model_is_az)
        return az_ctrl_write(buf, count);

    if (count < MISO_SIZE)
        return -EINVAL;

    {
        u8 tmp[MISO_SIZE];
        if (xget_bytes(tmp, buf, MISO_SIZE))
            return -EFAULT;
        spin_lock_irqsave(&miso_lock, flags);
        memcpy(inject_pending, tmp, MISO_SIZE);
        has_inject = 1;
        spin_unlock_irqrestore(&miso_lock, flags);
    }

    return MISO_SIZE;
}

/* A read returns the latest LED frame, and blocks until one is available:
 * 64 bytes, or on the XDJ-AZ the oldest queued copy of the four buses, 608
 * bytes. */
static ssize_t ctrl_read(struct file *filp, char __user *buf,
                          size_t count, loff_t *ppos)
{
    unsigned long flags;
    u8 tmp[XDJAZ_FRAME_LEN];
    size_t len = model_is_az ? XDJAZ_FRAME_LEN : LED_FRAME_SIZE;
    int ret;

    if (count < len)
        return -EINVAL;

    /* On the XDJ-AZ each queued copy goes to one reader. Another reader can
     * take the copy between the wake-up and the lock, so the queue is checked
     * again under the lock. */
    for (;;) {
        ret = wait_event_interruptible(mosi_wq, mosi_fresh);
        if (ret)
            return ret;
        spin_lock_irqsave(&mosi_lock, flags);
        if (!model_is_az || az_queue_count > 0)
            break;
        mosi_fresh = 0;
        spin_unlock_irqrestore(&mosi_lock, flags);
    }

    if (model_is_az) {
        memcpy(tmp, az_queue[az_queue_head], len);
        az_queue_head = (az_queue_head + 1) % AZ_QUEUE_LEN;
        az_queue_count--;
        mosi_fresh = az_queue_count > 0;
    } else {
        memcpy(tmp, mosi_frame, len);
        mosi_fresh = 0;
    }
    spin_unlock_irqrestore(&mosi_lock, flags);

    if (xput_bytes(buf, tmp, len))
        return -EFAULT;

    return len;
}

static const struct file_operations ctrl_fops = {
    .owner   = THIS_MODULE,
    .open    = ctrl_open,
    .release = ctrl_release,
    .read    = ctrl_read,
    .write   = ctrl_write,
};

/* ------------------------------------------------------------------ */
/* Module init / exit                                                 */
/* ------------------------------------------------------------------ */

/* Register the character device at minor and create its node. */
static int add_node(int minor, const struct file_operations *fops,
                    const char *name)
{
    int ret;

    cdev_init(&subucom_cdev[minor], fops);
    subucom_cdev[minor].owner = THIS_MODULE;
    ret = cdev_add(&subucom_cdev[minor], MKDEV(subucom_major, minor), 1);
    if (ret)
        return ret;

    subucom_dev[minor] = device_create(subucom_class, NULL,
                                       MKDEV(subucom_major, minor),
                                       NULL, "%s", name);
    if (IS_ERR(subucom_dev[minor])) {
        ret = PTR_ERR(subucom_dev[minor]);
        subucom_dev[minor] = NULL;
        cdev_del(&subucom_cdev[minor]);
        return ret;
    }
    return 0;
}

/* Remove every node that add_node() created. */
static void remove_nodes(void)
{
    int minor;

    for (minor = NDEVS - 1; minor >= 0; minor--) {
        if (!subucom_dev[minor])
            continue;
        device_destroy(subucom_class, MKDEV(subucom_major, minor));
        cdev_del(&subucom_cdev[minor]);
        subucom_dev[minor] = NULL;
    }
}

static int __init subucom_virt_init(void)
{
    dev_t devno;
    int ret, bus;

    ret = alloc_chrdev_region(&devno, MINOR_SPI, NDEVS, DRV_NAME);
    if (ret < 0) {
        pr_err("%s: alloc_chrdev_region failed: %d\n", DRV_NAME, ret);
        return ret;
    }
    subucom_major = MAJOR(devno);

#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 4, 0)
    subucom_class = class_create(CLASS_NAME);
#else
    subucom_class = class_create(THIS_MODULE, CLASS_NAME);
#endif
    if (IS_ERR(subucom_class)) {
        ret = PTR_ERR(subucom_class);
        pr_err("%s: class_create failed: %d\n", DRV_NAME, ret);
        goto err_unreg;
    }

    model_is_x = model && strcmp(model, "cdj3kx") == 0;
    model_is_1500x = model && strcmp(model, "cdj1500x") == 0;
    model_is_az = model && strcmp(model, "xdjaz") == 0;

    /* The sub-CPU device, then the ctrl device, then the XDJ-AZ's other
     * buses. */
    ret = add_node(MINOR_SPI, &spi_fops, spi_dev_name());
    if (ret)
        goto err_class;
    ret = add_node(MINOR_CTRL, &ctrl_fops, CTRL_DEV_NAME);
    if (ret)
        goto err_nodes;
    if (model_is_az) {
        for (bus = 1; bus < XDJAZ_BUSES; bus++) {
            ret = add_node(MINOR_AZ_BUS + bus - 1, &spi_fops, az_bus_names[bus]);
            if (ret)
                goto err_nodes;
            rx_bytes[bus] = XDJAZ_BUS_LEN;
        }
        rx_bytes[AZ_ERP] = XDJAZ_BUS_LEN;
    }

    init_waitqueue_head(&mosi_wq);

    if (model_is_1500x) {
        memset(miso_idle_model, 0, MISO_SIZE);
        miso_idle_model[0] = 0x01;
    } else if (model_is_x) {
        /* Format version 1 (u16 LE) and 2 pad bytes, then the CDJ-3000 frame at offset 4. */
        memset(miso_idle_model, 0, MISO_SIZE);
        miso_idle_model[0] = 0x01;
        memcpy(miso_idle_model + 4, miso_idle, MISO_SIZE - 2 - 4);
        miso_idle_model[16] &= ~0x01;
    } else {
        memcpy(miso_idle_model, miso_idle, MISO_SIZE);
    }

    /* Hold the model's service-mode combo during boot. */
    if (inject_testmode) {
        unsigned long flags;
        if (model_is_az) {
            /* subucom_read writes "on2" (service mode) for these erp bytes. */
            testmode_byte[0] = 16; testmode_mask[0] = 0x01;
            testmode_byte[1] = 17; testmode_mask[1] = 0x20;
        } else if (model_is_1500x) {
            /* pre-setting.sh enters ServiceMode on SHIFT and HOT CUE B. */
            testmode_byte[0] = 17; testmode_mask[0] = 0x01;
            testmode_byte[1] = 18; testmode_mask[1] = 0x40;
        } else if (model_is_x) {
            /* TEMPO RANGE: byte 10, mask 0x04 */
            testmode_byte[0] = 10; testmode_mask[0] = 0x04;
            /* MEMORY: byte 12, mask 0x01 */
            testmode_byte[1] = 12; testmode_mask[1] = 0x01;
        } else {
            /* BTN_TEMPO_RANGE: byte 6, mask 0x04 */
            testmode_byte[0] = 6; testmode_mask[0] = 0x04;
            /* BTN_CALL_PREV: byte 8, mask 0x08 */
            testmode_byte[1] = 8; testmode_mask[1] = 0x08;
        }
        spin_lock_irqsave(&miso_lock, flags);
        testmode_held = 1;
        spin_unlock_irqrestore(&miso_lock, flags);
        pr_info("%s: holding the testmode combo until the first LED frame\n",
                DRV_NAME);
    }

    if (model_is_az)
        pr_info("%s: /dev/subucom_spi1.0, spi2.0, spi3.0 and spi5.0 (major %d) "
                "and /dev/%s (minor %d) are ready\n",
                DRV_NAME, subucom_major, CTRL_DEV_NAME, MINOR_CTRL);
    else
        pr_info("%s: /dev/%s (major %d minor %d) and /dev/%s (minor %d) are ready\n",
                DRV_NAME, spi_dev_name(), subucom_major, MINOR_SPI,
                CTRL_DEV_NAME, MINOR_CTRL);
    return 0;

err_nodes: remove_nodes();
err_class: class_destroy(subucom_class);
err_unreg: unregister_chrdev_region(devno, NDEVS);
    return ret;
}

static void __exit subucom_virt_exit(void)
{
    remove_nodes();
    class_destroy(subucom_class);
    unregister_chrdev_region(MKDEV(subucom_major, MINOR_SPI), NDEVS);
    pr_info("%s: unloaded\n", DRV_NAME);
}

module_init(subucom_virt_init);
module_exit(subucom_virt_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("cdj3k-emu");
MODULE_DESCRIPTION("Virtual subucom_spi device for cdj3k-emu");
MODULE_ALIAS("subucom_virt");
