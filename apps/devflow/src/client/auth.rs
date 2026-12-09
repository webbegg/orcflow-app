//! Basic auth for the opencode server: `Authorization: Basic base64("opencode:<password>")`.
//! Base64 is written here (RFC 4648 §4, with padding) so the client needs no crate for it.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `input` in standard base64, padded with `=`.
pub fn base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let mut group = [0u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from(group[0]) << 16 | u32::from(group[1]) << 8 | u32::from(group[2]);
        // A partial group keeps only the sextets that hold input bits; the rest is padding.
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 0x3f) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The `Authorization` header value for `password`: the user name is always `opencode`.
pub fn basic_header(password: &str) -> String {
    format!("Basic {}", base64(format!("opencode:{password}").as_bytes()))
}
