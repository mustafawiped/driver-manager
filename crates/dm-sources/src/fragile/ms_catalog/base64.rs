//! The small base64 decoder for the Catalog's file digests (ARCHITECTURE.md 9.2):
//! standard alphabet (RFC 4648 section 4), padding required, nothing else accepted.

/// Decodes standard base64 with padding. `None` for any other input: a length that is not
/// a multiple of 4, a character outside the alphabet, misplaced or excess padding, or
/// non-zero bits after the last whole byte (a non-canonical encoding).
pub fn decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let quads = bytes.len() / 4;
    for (q, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let last = q + 1 == quads;
        let pad = chunk.iter().rev().take_while(|b| **b == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut v = [0u8; 4];
        for (i, b) in chunk[..4 - pad].iter().enumerate() {
            v[i] = value(*b)?;
        }
        let n = (u32::from(v[0]) << 18)
            | (u32::from(v[1]) << 12)
            | (u32::from(v[2]) << 6)
            | u32::from(v[3]);
        let [_, a, b, c] = n.to_be_bytes();
        match pad {
            0 => out.extend_from_slice(&[a, b, c]),
            1 => {
                if c != 0 {
                    return None;
                }
                out.extend_from_slice(&[a, b]);
            }
            _ => {
                if b != 0 || c != 0 {
                    return None;
                }
                out.push(a);
            }
        }
    }
    Some(out)
}

fn value(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Lowercase hex, as `PublishedHash::hex` wants it.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 0xF)]));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc4648_test_vectors() {
        for (plain, encoded) in [
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(decode(encoded).unwrap(), plain.as_bytes(), "{encoded}");
        }
        assert_eq!(decode("+/+/").unwrap(), [0xFB, 0xFF, 0xBF]);
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "",         // empty
            "Zg",       // padding required
            "Zg=",      // length
            "Zg===",    // length
            "Z===",     // too much padding
            "Zg==Zg==", // padding in the middle
            "Zh==",     // non-zero trailing bits
            "Zm9=",     // non-zero trailing bits
            "Zm9v-_==", // URL-safe alphabet
            "Zm 9v",    // whitespace
            "Zm9v\n",
        ] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn catalog_digests_decode_to_the_hex_in_the_file_name() {
        // From the saved DownloadDialog.aspx answer: the SHA-1 digest equals the hex in the
        // file name `..._63e362b5d90631a42779ff2986cd9e92eb2dc96f.cab`.
        let sha1 = decode("Y+NitdkGMaQnef8phs2ekustyW8=").unwrap();
        assert_eq!(sha1.len(), 20);
        assert_eq!(to_hex(&sha1), "63e362b5d90631a42779ff2986cd9e92eb2dc96f");
        let sha256 = decode("5ss08U/zNlA28q0uHSa7A6mGoA1ByGjTp4hTIw59vW8=").unwrap();
        assert_eq!(sha256.len(), 32);
        assert_eq!(
            to_hex(&sha256),
            "e6cb34f14ff3365036f2ad2e1d26bb03a986a00d41c868d3a78853230e7dbd6f"
        );
        assert_eq!(to_hex(&[0x00, 0x0f, 0xf0, 0xff]), "000ff0ff");
    }
}
