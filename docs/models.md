# cdj3k-emu - Models and slates

> This page lists what differs between the player models and where each
> difference lives in the code.

---

## A model is a spec

`cdj3k_emu_panel::Model` names a player; its `ModelSpec` (`cdj3k.rs`,
`cdj3kx.rs`, `cdj1500x.rs`, `xdjaz.rs`) carries everything that differs:
framebuffer size, touch space, the U-Boot `model` and system-revision
variables, the eMMC's device number, the `.UPD` file names, the MISO encoder,
the MOSI decoder and the LED profiles. Consumers read the spec and do not
match on the model. The only matches are `Model::spec`, the slate lookup
(`slate::for_model`), the eMMC layout and U-Boot variables (`emmc.rs`), the
XDJ-AZ's jog displays and the panel window's autosave name. To add a player,
write a spec with its encoder, add a `Model` variant, add a slate and add the
model to `emmc.rs`.

The MISO encoder is a `MisoCodec`: the UI describes the panel in a
model-neutral `PanelState` and the player's encoder writes its frame, so each
deck's quirks, such as an offset, a byte order, a tempo curve or the position
of its power flag, live in its own spec file.

The MOSI decoder is its mirror, a `MosiCodec`: the UI names a `Lamp` and the
player's decoder answers with a `LampState` (a bit, a step, a value or a
colour), or `None` for a lamp the player lacks. The CDJ-3000 and the
CDJ-3000X share one decoder over a `MosiMap` each; the CDJ-1500X and the
XDJ-AZ each have their own.

The XDJ-AZ is a two-deck unit. Its codecs answer per deck
(`MisoCodec::deck_button`, `MosiCodec::deck_lamp`, deck 0 first), and
`PanelState` carries the second deck's jog and tempo fader.

## Shell

`cdj3k_emu_ui::CdjShell` (`app/shell.rs`) hosts the picker, the setup window
(`SetupStep`) and the panel, and boots through the binary's `RuntimeHost`
(`app/cdj3k-emu/src/launch.rs`). The panel, `CdjApp`, outlives a model switch;
`CdjApp::switch_model` drops the shape caches and resets the scripted presses,
the cleared bits, the last input frame and the LED state, because they hold
offsets into the previous model's frames.

Each slot is its own process and holds one installation; its model is
`model=` in the slot's `settings.txt`. How an install reaches the slot is in
[Storage](storage.md). AppKit frame autosave is keyed by slot and model,
because each model's canvas has a different aspect ratio.

## Firmware

Every deck boots the same bundled 6.6 kernel through the same QEMU config,
`-smp 6` included: the CDJ-3000X firmware pins cryptsetup to core 4, and a
missing core fails that `taskset` call. What differs is
the Pioneer image (rootfs and player app) and what the spec feeds into it.

| | CDJ-3000 | CDJ-3000X | CDJ-1500X | XDJ-AZ |
|---|---|---|---|---|
| SoC | RK3399 | RK3399 | RK3566 | RK3399 |
| Player unit / process | `EP122.service` / `EP122` | `EP145.service` / `EP145` | `EP166.service` / `EP166` | `EP147.service` / `EP147` |
| `.UPD` name | `CDJ3K…` | `CDJ3000X…` | `CDJ1500X…`, `EP166…` | `XDJAZ…`, `EP147…` |
| Initramfs in the `.UPD` | in the kernel of `images.tar.gz` | in the kernel of `images.tar.gz` | the ramdisk of the FIT `images/boot.img` | in the kernel of `images.tar.gz` |
| U-Boot `model` | `CDJ3K-RK3399` | `CDJ3000X` | the product UUID `6516d11b-…` | `XDJAZ` |
| System revision variable | `rev_kernel` | `rev_system` | none | `rev_system` |
| eMMC (`virtio_blk.emmc_index`) | `mmcblk1` | `mmcblk1` | `mmcblk0` | `mmcblk1` |
| Framebuffer (`Model::main_lcd`) | 1280x720 | 1280x800 | 1280x800 | 1280x800 |
| Touch | the sub-CPU frame, read by the app | a `gt928` input device the shim synthesises | as the CDJ-3000X | as the CDJ-3000X |
| Sub-CPU device | `/dev/subucom_spi1.0` | `/dev/subucom_spi1.0` | `/dev/subucom_spi3.0` | `/dev/subucom_spi1.0`, `spi2.0`, `spi3.0`, `spi5.0` |
| `subucom_virt.ko model=` | `cdj3k` | `cdj3kx` (the shifted frame, below) | `cdj1500x` (a frame of its own, below) | `xdjaz` (four bus frames, below) |

The CDJ-3000X's and the XDJ-AZ's panels are 800x1280 portrait, rotated by
`apl_start.sh` with xrandr; on the virtual output those calls fall through
and virtio-gpu scans out landscape.

One patch set (`initramfs-patch/patch-rootfs.d/`) serves every image. The
dispatcher (`patch-rootfs.sh`) finds the player's unit and exports `APP_UNIT`,
`APP_NAME` and `APP_SLUG`; the steps order their services against that unit,
install the LD_PRELOAD drop-in under it and pass the slug on. Where the
images differ, a step checks what the rootfs holds, not the model:

- Patch 25 removes the stock Xorg `taskset` pins (core 3 on the CDJ-3000,
  core 5 on the CDJ-3000X and the XDJ-AZ) where the image has them, because
  the player's real-time threads on the pinned core starve Xorg.
- Patch 23 creates `/var/net_mlan0_state.dat` only when the image carries
  `wlan-monitor.sh` (the CDJ-3000X's, the CDJ-1500X's and the XDJ-AZ's do),
  and masks whichever unit runs it: `start-mlan0.service` on the CDJ-3000X
  and the XDJ-AZ, `start-wlan.service` on the CDJ-1500X.
  It also gives those images an `mlan0` interface: the kernel's built-in
  dummy interface, renamed at boot and left down, with eth0's address made
  local. Without it, service mode's version page re-runs `ifconfig mlan0`
  twice a second.
- Patch 14 copies `cabinet.img` onto the settings partition only when the
  install staged one, which it does when the image carries
  `images/cabinet.img`.
- Patch 20 waits on the player's own process name before unmounting.

A few steps check the slug, because the images do not show the difference:

- Patch 02 installs the bundled `dropbear_aarch64` on the CDJ-1500X and the
  XDJ-AZ, which ship no SSH server.
- Patch 14 reads the staged cabinet from the partition the deck's layout
  leaves free (see [Storage](storage.md)).
- Patch 16 sets Xorg's `AccelMethod` to `none` on the CDJ-1500X, whose
  modesetting build cannot allocate EXA pixmaps on virtio-gpu.
- Patch 18 writes the XDJ-AZ's `/etc/asound.conf`. EP147 waits until it can
  open the 10-channel output `outs` and the input `default`, and the shipped
  file binds them to a sound card the guest does not have. The patch sums the
  four deck pairs of `outs` to stereo on card 0 and serves `default`'s
  capture from the `null` plugin. The mixer's faders and levels do not apply
  to this stream.
- Patch 26 makes the CDJ-1500X's `Startup` read a missing ERP_RW GPIO as 0;
  otherwise it starts the USB updater, which `pre-setting.service` waits on.

In the shim, `core/` serves every deck; `cdj3kx/touch.c` acts only when
`deck_model()` resolves to the CDJ-3000X or the CDJ-1500X.

## CDJ-3000X sub-CPU frames

Both frames use the CDJ-3000's layout, shifted. The CDJ-3000X's MISO encoder
(`cdj3kx::Miso`) writes the CDJ-3000's fields (`cdj3k::write_fields`) and
buttons 4 bytes later, and its `MosiMap` (`cdj3kx::MOSI`) says where each lamp
sits. The codecs are the only code that turns a button or a lamp into an
offset.

- MISO: the whole CDJ-3000 frame sits behind a u16 format version, which must
  be non-zero or the app's `RxDataDispatcher::dispatch` drops the frame; the
  CRC stays at the end. Button bits are the CDJ-3000's. For Service Mode,
  `subucom_virt.ko model=cdj3kx` injects the service button combination that
  the CDJ-3000X's `subucom_read` expects. The CDJ-3000's SD-cover bit is a
  button here (`Btn::Usb2Stop`).
- Power: once the power-on bit has been set, the CDJ-3000X runs its shutdown
  preparation when it drops. The guest forwarder checks power at the
  CDJ-3000's position on the CDJ-3000 and the CDJ-3000X, so the encoder drops
  it there too.
- MOSI: the bitfield and the RGB triplets are shifted. The jog-ring level is a
  byte of its own, and PLAY, CUE and the selector ring are RGB lamps where the
  CDJ-3000 has single bits.

Touch: EP145 reads a Goodix `gt928` input device, not the frame's touch words.
The shim's `cdj3kx/touch.c` synthesises it from those words, which the host
fills in screen pixels (`Model::touch_units`) with `TOUCH_DOWN` set in the
x-coordinate word, because 0 is a valid pixel coordinate and cannot mean "no
touch".

## CDJ-1500X sub-CPU frames

Both frames are the CDJ-1500X's own, 32 bytes on `/dev/subucom_spi3.0`; the
codecs (`cdj1500x::Miso`, `cdj1500x::Mosi`) hold the layout.

- MISO: a non-zero format version at byte 0, data to byte 23, the
  CRC-16/X-25 big-endian at 24-25 (`subucom_virt.ko model=cdj1500x` stamps
  the same).
- The platter has no JOG ADJUST knob: its brake is fixed (`JogBrake::Fixed`).

## XDJ-AZ sub-CPU frames

The XDJ-AZ's panel reaches EP147 over four SPI buses, each a 128-byte frame
that the app reads as 152 bytes. On `ctrl.sock` a frame is the four bus
frames in a fixed slot order, 608 bytes in each direction; the codecs
(`xdjaz::Miso`, `xdjaz::Mosi`) hold the layout, and
[subucom](subucom.md#xdj-az-buses) lists the buses.

- MISO: each bus has its own idle frame (`ERP_IDLE`, `DECK2_IDLE`,
  `MIXER_IDLE` and `DECK1_IDLE` in `xdjaz.rs`, joined in `xdjaz::IDLE`)
  and its own CRC-16/X-25, little-endian, after its payload. A `FrameBit` is
  an offset in the whole 608-byte frame (`xdjaz::at(slot, byte)`).
- Touch and power: the encoder writes the touch words (`xdjaz::TOUCH_AT`) and
  the power flag (`xdjaz::POWER_FLAG`) into the erp bus past its 128 bytes.
  The guest reads them there and clears them before EP147 reads the frame.
- MOSI: the four buses in slot order, each holding its latest write
  zero-padded to 152 bytes. The guest sends one frame for every write that
  changes a bus, in order, so the host sees each piece of a jog display
  message.
- Controls: there is no BEAT LOOP encoder, direction lever or VINYL SPEED
  ADJUST knob. VINYL SPEED ADJUST is a button, and the jog brake is
  adjustable.

## Slates

```
crates/cdj3k-emu-ui/src/app/ui.rs        colours, UiScale, DebugSnapshot, draw_ui dispatch
crates/cdj3k-emu-ui/src/app/ui/
  draw_primitives{,/buttons}.rs          buttons, rotaries, borders (shared)
  draw_cache.rs                          static + button shape caches (shared)
  draw_jog{,/geometry,/statics}.rs       the jog assembly (shared)
  slate.rs                               Slate, for_model(model)
  slate/cdj3k.rs  + cdj3k/               REF 3185 x 4360
  slate/cdj3kx.rs + cdj3kx/              REF 3336 x 4659
  slate/cdj1500x.rs + cdj1500x/          REF 2440 x 3626
```

A slate exposes `REF_W`/`REF_H` and `draw_panel(app, ui)`: it fits its canvas
(`UiScale::fit`), paints the chassis and its sections, and places the shared
jog at `layout::jog_rect()` with a `JogChrome`. Sections are free functions
that take `&mut CdjApp`, so two slates can use the same function names. Zones are composed in each slate's
`layout.rs`. The CDJ-1500X's slate draws its own jog, keys and knobs instead,
and can tilt to show its front face and USB tray: `ui/tilt.rs` projects its
shapes and `app/tilt_input.rs` maps the pointer back onto the plan.

