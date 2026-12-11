# CDJ-3000X v1.83 firmware container (`ATCFW001`)

*Format notes for the decryptor in
[`crates/cdj3k-emu-firmware/src/atcfw.rs`](../crates/cdj3k-emu-firmware/src/atcfw.rs),
which is wired into the kernel-extraction pipeline. Last updated 2026-12-11.*

## TL;DR

From firmware **v1.83**, the inner `images.tar.gz` and `updater.tar.gz` of the
UPD are wrapped in a signed + encrypted container (`ATCFW001`). In v1.41 and
earlier those were plain gzip. The container is **AES-256-GCM per 4 MiB chunk**
with an **HMAC-SHA256-derived key** and an **ECDSA-P256 signature** for
authenticity. The decrypted payload is byte-for-byte the same shape as v1.41 (a
gzip tar containing the kernel `Image`, which embeds the EP145 rootfs as a gzip
cpio initramfs), so the rest of the toolchain is unchanged.

## Why this layer exists

The outer UPD is still LUKS, opened by the same shared `CDJ3kX.key` as before
(real header at byte 512 behind a 512-byte decoy). Because that LUKS key is a
*static shared secret*, the `ATCFW001` layer adds a **per-chunk AEAD + an
ECDSA-P256 signature** so a device can reject a tampered or forged image even if
the LUKS key is known. The **private** signing key is not present in the UPD;
only the **public** verify key is. Decryption does **not** need the signature —
the AES-GCM tags alone authenticate each chunk.

## Container layout

```
offset  size   field
0x00    8      magic "ATCFW001"
0x08    …      header fields (version 0x00800001 @0x08, …)
0x10    20     KDF info material  (feeds the key derivation — see below)
0x24    4      payload_size (u32 LE, total plaintext length)
0x2c    4      chunk_size   (u32 LE, = 0x400000 = 4 MiB)
0x30    4      nchunks      (u32 LE)
0x38    8      nonce base   (first 8 bytes of every chunk's GCM nonce)
0x40    …      (rest of the 0x80-byte header)
---- 0x80: body ----
repeat nchunks times:
  u32 LE  plaintext_len
  bytes   AES-256-GCM ciphertext  (plaintext_len bytes)
  16      GCM tag
---- trailer ----
  DER ECDSA-P256 signature (≈71 bytes, 30 45 02 20 .. 02 21 00 ..)
  u32 LE siglen (= 0x47)
```

## Crypto

```
key   = HMAC-SHA256(IKM, b"ATCFW001-KDF\0" + header[0x10:0x24])
nonce = header[0x38:0x40]  ‖  u32le(chunk_index)            # 12 bytes, GCM
aad   = b"ATCFW001-CHUNK-AAD\0" + header[0x00:0x80]
        + u32le(chunk_index) + u32le(plaintext_len)         # 155 bytes
chunk_plaintext = AES-256-GCM-decrypt(key, nonce, ciphertext, tag, aad)
payload = concat(chunk_plaintext for chunk_index in 0..nchunks)
```

- **Cipher:** AES-256-GCM with a 12-byte IV.
- **Key derivation is a single HMAC, not full HKDF:** the AES key is
  `HMAC-SHA256(IKM, info)` with one 32-byte output.
- **IKM** is a 32-byte build-global constant. It is **not stored in this
  repository.** It is recovered at install time from the plaintext `Updater`
  that ships *unencrypted* at the root of the UPD's own LUKS container, as the
  XOR of the two adjacent 32-byte windows at file offsets `0x479de0` and
  `0x479e00` — see `atcfw::ikm_from_updater`. Because the key is always derived
  from the firmware being installed, a build that rotates it keeps working with
  no change here.

## Using it

Nothing extra to run: provisioning a v1.83+ UPD handles this automatically.
During `extract_kernel`, once the outer LUKS container is open, the pipeline
notices the `ATCFW001` magic on `images.tar.gz`, reads the plaintext `Updater`
from the container root, derives the IKM with `atcfw::ikm_from_updater`, and
unwraps the payload in memory. v1.41 and earlier (plain gzip) pass straight
through. The full UPD flow is otherwise unchanged: outer LUKS decrypt
(with `CDJ3kX.key`) → inner ATCFW decrypt (automatic) → kernel `Image` →
embedded EP145 rootfs.

## What changed v1.41 → v1.83 (context)

- `release 1.41 → 1.83`; app.rev `6071f9dac → 2c1dc6335`; system.rev changed.
- **Unchanged:** `sub.rev` / `subucom.mot.gz` (panel/MCU firmware), and
  `miniloader.img` + `trust.img` (RK secure-boot root) are byte-identical.
- `uboot.img` + `cabinet.img` changed; v1.83 adds top-level `genkey_pb` /
  `genkey_pr` (per-unit identity-key *provisioning*, not the firmware signer),
  `resource.img`, and `updater.tar.gz`.
- `usb_update.sh` is hardened: masks/kills getty + ssh/dropbear during update
  and pins the Updater to cores 4,5 (`taskset -c 4,5`).
