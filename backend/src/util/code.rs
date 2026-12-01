use rand::seq::IndexedRandom;

/// Length of public booking reference codes (`DATABASE.md`: 10 characters).
pub const BOOKING_CODE_LEN: usize = 10;

/// Unambiguous uppercase alphanumeric alphabet (excludes `0`, `O`, `1`, `I`).
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Generate a random 10-character booking code without visually ambiguous characters (`0/O/1/I`).
pub fn generate_booking_code() -> String {
    let mut rng = rand::rng();
    let mut code = String::with_capacity(BOOKING_CODE_LEN);

    for _ in 0..BOOKING_CODE_LEN {
        let ch = CODE_ALPHABET.choose(&mut rng).copied().unwrap_or(b'A');
        code.push(char::from(ch));
    }

    code
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn generates_10_char_code_without_ambiguous_characters() {
        let forbidden = ['0', 'O', '1', 'I'];

        for _ in 0..500 {
            let code = generate_booking_code();
            assert_eq!(code.len(), BOOKING_CODE_LEN);
            assert!(
                code.bytes().all(|b| CODE_ALPHABET.contains(&b)),
                "unexpected character in code: {code}"
            );
            for ch in forbidden {
                assert!(!code.contains(ch), "forbidden char {ch} in code {code}");
            }
        }
    }

    #[test]
    fn generated_codes_are_not_constant() {
        let sample: HashSet<String> = (0..50).map(|_| generate_booking_code()).collect();
        assert!(sample.len() > 1, "expected distinct random booking codes");
    }
}
