//! The key that opens a `.UPD`, a LUKS1 container. The install guest opens
//! the container with cryptsetup; this module only reads the key.

use std::io;
use std::path::Path;

/// A LUKS keyfile (raw binary, typically 32 bytes for AES-256).
pub struct LuksKey(pub Vec<u8>);

impl LuksKey {
    /// The keyfiles to try, in order: the bytes as given and, when they are
    /// base64 text, their decoding. cryptsetup passes a keyfile's bytes to
    /// PBKDF2 unchanged, and some keys are distributed as base64 text.
    pub fn candidates(&self) -> Vec<Vec<u8>> {
        let mut candidates = vec![self.0.clone()];
        if let Ok(text) = std::str::from_utf8(&self.0) {
            let stripped: String = text.chars().filter(|c| !c.is_ascii_whitespace()).collect();
            if let Some(decoded) = try_base64(&stripped).filter(|d| !d.is_empty() && *d != self.0) {
                candidates.push(decoded);
            }
        }
        candidates
    }

    pub fn from_file(path: &Path) -> io::Result<Self> {
        Ok(Self(std::fs::read(path)?))
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Parses a key typed by the user, trying in order:
    ///   1. A hex string (0-9 a-f A-F), with whitespace and colons stripped.
    ///   2. Base64, standard or URL-safe, with or without `=` padding.
    ///   3. A file path, whose content is used as raw bytes.
    pub fn from_user_input(s: &str) -> Result<Self, String> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err("key is empty".into());
        }

        // Strip all ASCII whitespace for hex/base64 attempts.
        let clean: String = trimmed
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect();

        // 1. Hex: only hex digits (and colons, which we strip).
        let hex_clean: String = clean.chars().filter(|c| *c != ':').collect();
        let all_hex = hex_clean.chars().all(|c| c.is_ascii_hexdigit());
        if all_hex && hex_clean.len().is_multiple_of(2) && !hex_clean.is_empty() {
            let bytes = (0..hex_clean.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex_clean[i..i + 2], 16).unwrap())
                .collect();
            return Ok(Self(bytes));
        }

        // 2. Base64, standard (+/) or URL-safe (-_), with or without `=` padding.
        if let Some(bytes) = try_base64(&clean) {
            return Ok(Self(bytes));
        }

        // 3. A file path. Like cryptsetup, pass the file's raw bytes to PBKDF2
        //    without interpreting them.
        let path = std::path::Path::new(trimmed);
        if path.exists() {
            let raw =
                std::fs::read(path).map_err(|e| format!("could not read the key file: {e}"))?;
            return Ok(Self(raw));
        }

        let b64_note = if clean.ends_with('=') {
            let stripped_len = clean.trim_end_matches('=').len();
            let remainder = stripped_len % 4;
            format!(
                "base64: without padding the key has {stripped_len} characters, {remainder} \
                     more than a multiple of 4; valid base64 needs a multiple of 4, so the \
                     input may be truncated."
            )
        } else {
            format!(
                "base64: the key has {} characters, {} more than a multiple of 4.",
                clean.len(),
                clean.len() % 4
            )
        };
        Err(format!(
            "Could not parse the key as hex ({} characters, {}), as base64 or as a file path.\n\
             {b64_note}\n\
             Tip: enter the path to the .key file instead of pasting its contents.",
            hex_clean.len(),
            if all_hex {
                "valid hex but an odd length"
            } else {
                "contains non-hex characters"
            },
        ))
    }
}

/// Tries every base64 variant: standard (+/) and URL-safe (-_), with and
/// without `=` padding. Trailing `=` is stripped before padding is re-added,
/// so an input with wrong padding, such as "abc==", still decodes.
fn try_base64(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let stripped = s.trim_end_matches('=');
    for pad in 0usize..=2 {
        let padded: std::borrow::Cow<str> = if pad == 0 {
            stripped.into()
        } else {
            format!("{}{}", stripped, "=".repeat(pad)).into()
        };
        let p = padded.as_ref();
        if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(p) {
            return Some(b);
        }
        if let Ok(b) = base64::engine::general_purpose::URL_SAFE.decode(p) {
            return Some(b);
        }
        if let Ok(b) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p) {
            return Some(b);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_keys_parse_as_hex_then_base64() {
        assert_eq!(
            LuksKey::from_user_input("de:ad be ef").unwrap().0,
            [0xde, 0xad, 0xbe, 0xef]
        );
        assert_eq!(LuksKey::from_user_input("dmVuZG9y").unwrap().0, b"vendor");
        assert_eq!(LuksKey::from_user_input("dmVuZG9y==").unwrap().0, b"vendor");
        assert!(LuksKey::from_user_input("  ").is_err());
        assert!(LuksKey::from_user_input("not a key!").is_err());
    }

    #[test]
    fn a_base64_keyfile_is_also_tried_decoded() {
        let key = LuksKey::from_bytes(b"dmVuZG9y\n".to_vec());
        assert_eq!(
            key.candidates(),
            [b"dmVuZG9y\n".to_vec(), b"vendor".to_vec()]
        );
    }

    #[test]
    fn a_binary_keyfile_is_tried_as_it_is() {
        let key = LuksKey::from_bytes(vec![0xff, 0x00, 0x13]);
        assert_eq!(key.candidates(), [vec![0xff, 0x00, 0x13]]);
    }
}
