//! Bytes inside JSON: the standard base64, with its padding. Both ends are ours, so only what
//! [`encode`] writes is read.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (0..3).fold(0u32, |n, i| n << 8 | c.get(i).copied().unwrap_or(0) as u32);
        for i in 0..4 {
            let letter = LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char;
            out.push(if i <= c.len() { letter } else { '=' });
        }
    }
    out
}

fn value(letter: u8) -> Option<u32> {
    Some(match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32)
}

/// None: not what [`encode`] writes.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let last = (text.len() / 4).saturating_sub(1);
    for (i, four) in text.chunks_exact(4).enumerate() {
        let none = if i == last { four.iter().rev().take(2).take_while(|&&l| l == b'=').count() } else { 0 };
        let mut n = 0;
        for &letter in &four[..4 - none] {
            n = n << 6 | value(letter)?;
        }
        n <<= 6 * none;
        // One text for the same bytes: what the padding leaves out is zero.
        if n & ((1 << (8 * none)) - 1) != 0 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..4 - none]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_texts() {
        for (bytes, text) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(encode(bytes.as_bytes()), text);
            assert_eq!(decode(text).as_deref(), Some(bytes.as_bytes()));
        }
        assert_eq!(encode(&[0xFB, 0xFF, 0xBF]), "+/+/");
    }

    #[test]
    fn bytes_of_every_length_come_back() {
        for n in 0..600usize {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 167 + n) as u8).collect();
            let text = encode(&bytes);
            assert_eq!(text.len(), n.div_ceil(3) * 4);
            assert_eq!(decode(&text), Some(bytes));
        }
    }

    #[test]
    fn what_is_not_base64_is_refused() {
        for bad in ["Zg", "Zg=", "Z===", "====", "Zg==Zg==", "Zm9v\n", "Zm 9", "Zm-_", "Zh==", "Zm9=", "éé", "=Zg="] {
            assert_eq!(decode(bad), None, "{bad}");
        }
    }
}
