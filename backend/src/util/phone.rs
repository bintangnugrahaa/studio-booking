/// Normalize an Indonesian WhatsApp phone number (`08...`, `62...`, `+62...`) into `62xxxxxxxxxx`.
pub fn normalize_whatsapp_phone(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Nomor WhatsApp wajib diisi.");
    }

    // Strip common visual separators while rejecting arbitrary punctuation.
    let compact: String = trimmed.chars().filter(|c| *c != ' ' && *c != '-').collect();

    let rest = if let Some(after_plus62) = compact.strip_prefix("+62") {
        after_plus62
    } else if let Some(after_62) = compact.strip_prefix("62") {
        after_62
    } else if compact.starts_with("08") {
        &compact[1..]
    } else {
        return Err("Nomor WhatsApp harus diawali 08, 62, atau +62.");
    };

    if !rest.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Nomor WhatsApp hanya boleh berisi angka.");
    }

    if !rest.starts_with('8') {
        return Err("Nomor WhatsApp tidak valid; pastikan format setelah 62 diawali angka 8.");
    }

    // Total length `62` + `rest`: 11..=15 digits (covers 10..=14 digit `08...` Indonesian mobile numbers).
    if !(9..=13).contains(&rest.len()) {
        return Err("Panjang nomor WhatsApp harus antara 10 sampai 14 digit (format 08...).");
    }

    Ok(format!("62{rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_valid_indonesian_whatsapp_formats() {
        assert_eq!(
            normalize_whatsapp_phone("081234567890"),
            Ok("6281234567890".to_string())
        );
        assert_eq!(
            normalize_whatsapp_phone("6281234567890"),
            Ok("6281234567890".to_string())
        );
        assert_eq!(
            normalize_whatsapp_phone("+6281234567890"),
            Ok("6281234567890".to_string())
        );
        assert_eq!(
            normalize_whatsapp_phone("  +62 812-3456-7890  "),
            Ok("6281234567890".to_string())
        );
        assert_eq!(
            normalize_whatsapp_phone("0812 3456 78"),
            Ok("62812345678".to_string())
        );
        assert_eq!(
            normalize_whatsapp_phone("08123456789012"),
            Ok("628123456789012".to_string())
        );
    }

    #[test]
    fn rejects_invalid_phone_formats() {
        for invalid in [
            "",
            "   ",
            "0211234567",
            "+181234567890",
            "6208123456789",
            "+6208123456789",
            "621234567890",
            "08123",
            "081234567890123",
            "08123abc456",
            "+62+8123456789",
            "0812_3456_789",
        ] {
            assert!(
                normalize_whatsapp_phone(invalid).is_err(),
                "expected error for phone input '{invalid}'"
            );
        }
    }
}
