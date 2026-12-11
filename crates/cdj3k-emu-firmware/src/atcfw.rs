//! Decrypts Pioneer's `ATCFW001` firmware container (CDJ-3000X v1.83+).
//!
//! From v1.83 the inner `images/images.tar.gz` (and `updater.tar.gz`) is no
//! longer plain gzip: it is wrapped in a signed + encrypted container. In
//! v1.41 and earlier the archive was plain gzip and needs no unwrapping.
//!
//! Layout (all integers little-endian):
//! ```text
//!   0x00  8    magic "ATCFW001"
//!   0x10  20   key-derivation material (feeds the HMAC info)
//!   0x24  4    payload_size (total plaintext length)
//!   0x2c  4    chunk_size (= 0x400000)
//!   0x30  4    nchunks
//!   0x38  8    nonce base (first 8 bytes of every chunk's GCM nonce)
//!   0x80  ..   body: nchunks x [u32 plaintext_len | AES-256-GCM ct | 16B tag]
//!   tail       DER ECDSA-P256 signature + u32 siglen (not needed to decrypt)
//! ```
//!
//! Crypto (see `docs/atcfw-firmware-format.md`):
//! ```text
//!   key   = HMAC-SHA256(IKM, b"ATCFW001-KDF\0" + header[0x10..0x24])
//!   nonce = header[0x38..0x40] || u32le(chunk_index)
//!   aad   = b"ATCFW001-CHUNK-AAD\0" + header[0..0x80]
//!           + u32le(chunk_index) + u32le(plaintext_len)
//!   plaintext_chunk = AES-256-GCM-decrypt(key, nonce, ciphertext || tag, aad)
//! ```
//! The ECDSA-P256 signature only adds authenticity on top of the per-chunk
//! GCM tags, so it is not checked here (decryption already authenticates).
//!
//! The IKM is *not* shipped in this crate. It is a build-global constant that
//! Pioneer stores (XOR-obfuscated) in the plaintext `Updater` binary at the
//! root of the UPD's LUKS container. [`ikm_from_updater`] recovers it at
//! install time from the very UPD the user is decrypting, so this code carries
//! only the *method* — never a key. A future firmware may rotate the IKM; it is
//! then re-derived automatically from that build's Updater.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const MAGIC: &[u8; 8] = b"ATCFW001";
const KDF_LABEL: &[u8] = b"ATCFW001-KDF\0";
const AAD_LABEL: &[u8] = b"ATCFW001-CHUNK-AAD\0";
const HEADER_LEN: usize = 0x80;
const TAG_LEN: usize = 16;

/// File offset of the obfuscated IKM window in the v1.83 `Updater` ELF
/// (`.rodata` vaddr 0x879d00, file offset 0x479d00). Two adjacent 32-byte
/// windows — at +0xe0 and +0x100 — XOR together to the key.
const IKM_WINDOW_A: usize = 0x479d00 + 0xe0;
const IKM_WINDOW_B: usize = 0x479d00 + 0x100;

#[derive(Debug)]
pub enum AtcfwError {
    /// Not an ATCFW container (missing magic). Caller should treat the input
    /// as a plain archive.
    NotAtcfw,
    /// The container is malformed (truncated header/body, bad length field).
    Malformed(&'static str),
    /// A chunk failed AES-GCM authentication (wrong key/IKM, or tampering).
    AuthFailed(u32),
    /// The IKM could not be recovered from the supplied `Updater` binary
    /// (too small, or a firmware that moved/rotated the obfuscated window).
    NoIkm(&'static str),
}

impl std::fmt::Display for AtcfwError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AtcfwError::NotAtcfw => write!(f, "not an ATCFW001 container"),
            AtcfwError::Malformed(s) => write!(f, "malformed ATCFW001 container: {s}"),
            AtcfwError::AuthFailed(i) => {
                write!(f, "ATCFW001 chunk {i} failed authentication (wrong IKM?)")
            }
            AtcfwError::NoIkm(s) => {
                write!(f, "could not derive the ATCFW001 key from the Updater: {s}")
            }
        }
    }
}

/// True when `data` begins with the ATCFW001 magic.
pub fn is_atcfw(data: &[u8]) -> bool {
    data.len() >= MAGIC.len() && &data[..MAGIC.len()] == MAGIC
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
}

/// Recover the 32-byte ATCFW Input Keying Material from the plaintext
/// `Updater` ELF that Pioneer ships *unencrypted* at the root of the UPD's
/// LUKS container. The value is stored XOR-obfuscated as two adjacent 32-byte
/// `.rodata` windows that XOR to the key. No key is embedded in this crate;
/// it is derived from the UPD the user already supplies.
pub fn ikm_from_updater(updater: &[u8]) -> Result<[u8; 32], AtcfwError> {
    let wa = updater
        .get(IKM_WINDOW_A..IKM_WINDOW_A + 32)
        .ok_or(AtcfwError::NoIkm("Updater is smaller than the IKM window"))?;
    let wb = updater
        .get(IKM_WINDOW_B..IKM_WINDOW_B + 32)
        .ok_or(AtcfwError::NoIkm("Updater is smaller than the IKM window"))?;
    let mut ikm = [0u8; 32];
    for (k, slot) in ikm.iter_mut().enumerate() {
        *slot = wa[k] ^ wb[k];
    }
    Ok(ikm)
}

/// Decrypt an ATCFW001 container with an explicit IKM.
pub fn decrypt_with_ikm(data: &[u8], ikm: &[u8]) -> Result<Vec<u8>, AtcfwError> {
    if !is_atcfw(data) {
        return Err(AtcfwError::NotAtcfw);
    }
    if data.len() < HEADER_LEN {
        return Err(AtcfwError::Malformed("shorter than the header"));
    }
    let header = &data[..HEADER_LEN];
    let payload_size = le32(header, 0x24).ok_or(AtcfwError::Malformed("no payload_size"))? as usize;
    let nchunks = le32(header, 0x30).ok_or(AtcfwError::Malformed("no nchunks"))?;
    let nonce_base = &header[0x38..0x40];

    // key = HMAC-SHA256(IKM, "ATCFW001-KDF\0" + header[0x10..0x24])
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(ikm)
        .map_err(|_| AtcfwError::Malformed("bad IKM length"))?;
    mac.update(KDF_LABEL);
    mac.update(&header[0x10..0x24]);
    let key = mac.finalize().into_bytes();
    let cipher = Aes256Gcm::new(&key);

    let mut out = Vec::with_capacity(payload_size);
    let mut off = HEADER_LEN;
    for i in 0..nchunks {
        let clen = le32(data, off).ok_or(AtcfwError::Malformed("truncated chunk length"))? as usize;
        off += 4;
        let end = off
            .checked_add(clen)
            .and_then(|e| e.checked_add(TAG_LEN))
            .filter(|&e| e <= data.len())
            .ok_or(AtcfwError::Malformed("chunk runs past end of file"))?;
        let ct_and_tag = &data[off..end];
        off = end;

        let mut nonce_bytes = [0u8; 12];
        nonce_bytes[..8].copy_from_slice(nonce_base);
        nonce_bytes[8..].copy_from_slice(&i.to_le_bytes());

        let mut aad = Vec::with_capacity(AAD_LABEL.len() + HEADER_LEN + 8);
        aad.extend_from_slice(AAD_LABEL);
        aad.extend_from_slice(header);
        aad.extend_from_slice(&i.to_le_bytes());
        aad.extend_from_slice(&(clen as u32).to_le_bytes());

        let pt = cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: ct_and_tag,
                    aad: &aad,
                },
            )
            .map_err(|_| AtcfwError::AuthFailed(i))?;
        out.extend_from_slice(&pt);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes_gcm::aead::Aead;

    /// Build a valid container the same way the firmware does, then check we
    /// decrypt it back. Guards the exact key/nonce/AAD construction.
    fn seal(ikm: &[u8], chunks: &[&[u8]]) -> Vec<u8> {
        let mut header = vec![0u8; HEADER_LEN];
        header[..MAGIC.len()].copy_from_slice(MAGIC);
        let payload: usize = chunks.iter().map(|c| c.len()).sum();
        header[0x24..0x28].copy_from_slice(&(payload as u32).to_le_bytes());
        header[0x2c..0x30].copy_from_slice(&0x400000u32.to_le_bytes());
        header[0x30..0x34].copy_from_slice(&(chunks.len() as u32).to_le_bytes());
        header[0x38..0x40].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        // distinctive KDF material so a wrong slice would change the key
        header[0x10..0x24].copy_from_slice(&[0xAB; 0x14]);

        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(ikm).unwrap();
        mac.update(KDF_LABEL);
        mac.update(&header[0x10..0x24]);
        let key = mac.finalize().into_bytes();
        let cipher = Aes256Gcm::new(&key);

        let mut out = header.clone();
        for (i, pt) in chunks.iter().enumerate() {
            let i = i as u32;
            let mut nonce = [0u8; 12];
            nonce[..8].copy_from_slice(&header[0x38..0x40]);
            nonce[8..].copy_from_slice(&i.to_le_bytes());
            let mut aad = Vec::new();
            aad.extend_from_slice(AAD_LABEL);
            aad.extend_from_slice(&header);
            aad.extend_from_slice(&i.to_le_bytes());
            aad.extend_from_slice(&(pt.len() as u32).to_le_bytes());
            let ct = cipher
                .encrypt(Nonce::from_slice(&nonce), Payload { msg: pt, aad: &aad })
                .unwrap();
            out.extend_from_slice(&(pt.len() as u32).to_le_bytes());
            out.extend_from_slice(&ct); // ct already includes the 16-byte tag
        }
        out
    }

    #[test]
    fn round_trip() {
        let ikm = [0x11u8; 32];
        let c0 = b"the quick brown fox".as_slice();
        let c1 = b"jumps over the lazy dog, and then some more bytes".as_slice();
        let sealed = seal(&ikm, &[c0, c1]);
        assert!(is_atcfw(&sealed));
        let pt = decrypt_with_ikm(&sealed, &ikm).unwrap();
        assert_eq!(pt, [c0, c1].concat());
    }

    #[test]
    fn wrong_ikm_fails_auth() {
        let sealed = seal(&[0x11u8; 32], &[b"hello".as_slice()]);
        match decrypt_with_ikm(&sealed, &[0x22u8; 32]) {
            Err(AtcfwError::AuthFailed(0)) => {}
            other => panic!("expected AuthFailed(0), got {other:?}"),
        }
    }

    #[test]
    fn plain_gzip_passes_through() {
        let gz = vec![0x1f, 0x8b, 0x08, 0x00, 0x11, 0x22];
        assert!(!is_atcfw(&gz));
        // Not a container, so the IKM is irrelevant and the bytes pass through.
        assert_eq!(unwrap_if_atcfw(gz.clone(), &[0u8; 32]).unwrap(), gz);
    }

    #[test]
    fn ikm_carved_from_updater_windows() {
        // Synthesise an Updater whose two obfuscation windows XOR to a known
        // key, and check the carve reproduces it. Guards the offsets + XOR.
        let want: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(7) ^ 0x5a);
        let mask: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_add(0x3c));
        let mut updater = vec![0u8; IKM_WINDOW_B + 32];
        for i in 0..32 {
            updater[IKM_WINDOW_A + i] = want[i] ^ mask[i];
            updater[IKM_WINDOW_B + i] = mask[i];
        }
        assert_eq!(ikm_from_updater(&updater).unwrap(), want);
        // A too-small Updater is reported, not panicked on.
        assert!(matches!(
            ikm_from_updater(&[0u8; 16]),
            Err(AtcfwError::NoIkm(_))
        ));
    }
}

/// If `data` is an ATCFW001 container, decrypt it with `ikm` to its plaintext
/// archive; otherwise return it unchanged (so `ikm` is unused). This is the
/// convenient entry point for the extraction pipeline: v1.41 archives pass
/// straight through, v1.83+ archives are unwrapped with the IKM carved from the
/// UPD's Updater via [`ikm_from_updater`].
pub fn unwrap_if_atcfw(data: Vec<u8>, ikm: &[u8]) -> Result<Vec<u8>, AtcfwError> {
    if is_atcfw(&data) {
        decrypt_with_ikm(&data, ikm)
    } else {
        Ok(data)
    }
}
