//! Keeps the client IDs from being readable in the program file. This is no protection: whoever
//! reads this source can undo it. It only stops people and tools that search files for secrets.
//!
//! `build.rs` uses this file too.

use sha2::{Digest as _, Sha256};

/// Numbers instead of a text, which would stand out in a list of all texts in the program file.
const KEY: [u32; 8] = [
    0x9e8d_f3a1,
    0xc7b4_86ed,
    0xf1a9_92d8,
    0x8bfc_e5b7,
    0xd4e6_99ca,
    0xa3cf_bd81,
    0xec95_d7f6,
    0xb2da_8ee9,
];

/// Turns a name into a number, so that the name itself is not in the program file either.
pub const fn tag(name: &str) -> u64 {
    // FNV-1a.
    let (bytes, mut hash, mut i) = (name.as_bytes(), 0xcbf2_9ce4_8422_2325u64, 0);
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    hash
}

/// Doing it twice gives the original. Each tag has its own mask.
fn mask(tag: u64, bytes: &[u8]) -> Vec<u8> {
    let masks = (0u32..).flat_map(|i| {
        let mut block = Sha256::new();
        for number in KEY {
            block.update(number.rotate_left(i).to_le_bytes());
        }
        block.update(i.to_le_bytes());
        block.update(tag.to_le_bytes());
        block.finalize().to_vec()
    });
    bytes.iter().zip(masks).map(|(b, m)| b ^ m).collect()
}

#[allow(dead_code, reason = "only build.rs needs it")]
pub fn hide(tag: u64, text: &str) -> String {
    let bytes = mask(tag, text.as_bytes());
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[allow(dead_code, reason = "build.rs does not need it")]
pub fn reveal(tag: u64, hidden: &str) -> Option<String> {
    let digits = hidden.as_bytes().chunks(2);
    let bytes: Option<Vec<_>> = digits
        .map(|d| u8::from_str_radix(std::str::from_utf8(d).ok()?, 16).ok())
        .collect();
    String::from_utf8(mask(tag, &bytes?)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveals_what_it_hides() {
        let text = "some client ID that is longer than one block of the mask";
        let (a, b) = (tag("a"), tag("b"));
        let hidden = hide(a, text);
        assert_eq!(reveal(a, &hidden).as_deref(), Some(text));
        assert_ne!(reveal(b, &hidden).as_deref(), Some(text));
        assert_ne!(hidden, hide(b, text));
        assert_eq!(reveal(a, "xy"), None);
    }
}
