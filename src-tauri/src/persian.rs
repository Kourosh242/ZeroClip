use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use md5::Md5;
use regex::Regex;
use sha2::{Digest, Sha256};

pub fn to_english_digits(input: &str) -> String {
    crate::classifier::normalize_persian_digits(input)
}

pub fn to_persian_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '0' => '۰',
            '1' => '۱',
            '2' => '۲',
            '3' => '۳',
            '4' => '۴',
            '5' => '۵',
            '6' => '۶',
            '7' => '۷',
            '8' => '۸',
            '9' => '۹',
            _ => c,
        })
        .collect()
}

pub fn fix_persian_text(input: &str) -> String {
    let mut s = input
        .replace('ي', "ی")
        .replace('ك', "ک")
        .replace('ۀ', "هٔ")
        .replace("  ", " ");

    // Fix common ZWNJ prefixes/suffixes
    let zwnj = "\u{200C}";
    let mi_re = Regex::new(r"(^|\s)(ن?می)\s+([^\s]+)").unwrap();
    s = mi_re.replace_all(&s, format!("$1$2{}$3", zwnj)).to_string();

    let ha_re = Regex::new(r"([^\s]+)\s+(ها|های|هایی|هایم|هایت|هایش|هایمان|هایتان|هایشان)(\s|$)").unwrap();
    s = ha_re.replace_all(&s, format!("$1{}$2$3", zwnj)).to_string();

    s.trim().to_string()
}

pub fn fix_keyboard_layout(input: &str) -> String {
    let en_to_fa: &[(char, char)] = &[
        ('q', 'ض'), ('w', 'ص'), ('e', 'ث'), ('r', 'ق'), ('t', 'ف'), ('y', 'غ'), ('u', 'ع'), ('i', 'ه'), ('o', 'خ'), ('p', 'ح'), ('[', 'ج'), (']', 'چ'),
        ('a', 'ش'), ('s', 'س'), ('d', 'ی'), ('f', 'ب'), ('g', 'ل'), ('h', 'ا'), ('j', 'ت'), ('k', 'ن'), ('l', 'م'), (';', 'ک'), ('\'', 'گ'),
        ('z', 'ظ'), ('x', 'ط'), ('c', 'ز'), ('v', 'ر'), ('b', 'ذ'), ('n', 'د'), ('m', 'پ'), (',', 'و'), ('.', '.'), ('/', '/'),
        ('Q', 'ْ'), ('W', 'ٌ'), ('E', 'ٍ'), ('R', 'ً'), ('T', 'ُ'), ('Y', 'ِ'), ('U', 'َ'), ('I', 'ّ'), ('O', ']'), ('P', '['),
        ('A', 'ؤ'), ('S', 'ئ'), ('D', 'ي'), ('F', 'إ'), ('G', 'أ'), ('H', 'آ'), ('J', 'ة'), ('K', '»'), ('L', '«'),
        ('Z', 'ك'), ('X', 'ٓ'), ('C', 'ژ'), ('V', 'ٰ'), ('B', '‌'), ('N', 'ٔ'), ('M', 'ء'),
    ];

    // Nothing to convert when there are no letters at all (digits / punctuation only,
    // e.g. "12,345.50" must not become "12و345.50").
    if !input.chars().any(|c| c.is_alphabetic()) {
        return input.to_string();
    }

    // The key map is a layout, not an alphabet: `[` -> `ج` and `P` -> `[` are both
    // entries, so a Persian sentence containing ASCII punctuation was rewritten
    // into junk on the way back to English ("سلام [۱] دنیا" became
    // "sghl P۱O nkdh"). ASCII punctuation that exists on both layouts is passed
    // through untouched in both directions.
    const KEEP_AS_IS: [char; 24] = [
        '[', ']', '{', '}', '(', ')', '<', '>', ':', '"', '|', '?', '!', '@', '#', '$',
        '%', '^', '&', '*', '+', '=', '~', '`',
    ];

    let is_mostly_ascii = input.chars().filter(|c| c.is_ascii_alphabetic()).count()
        >= input.chars().filter(|c| !c.is_ascii() && !c.is_whitespace()).count();

    if is_mostly_ascii {
        input
            .chars()
            .map(|c| {
                if KEEP_AS_IS.contains(&c) {
                    return c;
                }
                en_to_fa
                    .iter()
                    .find(|(en, _)| *en == c)
                    .map(|(_, fa)| *fa)
                    .unwrap_or(c)
            })
            .collect()
    } else {
        input
            .chars()
            .map(|c| {
                if KEEP_AS_IS.contains(&c) {
                    return c;
                }
                en_to_fa
                    .iter()
                    .find(|(_, fa)| *fa == c)
                    .map(|(en, _)| *en)
                    .unwrap_or(c)
            })
            .collect()
    }
}

pub fn json_prettify(input: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(input.trim()).map_err(|e| format!("Invalid JSON: {}", e))?;
    serde_json::to_string_pretty(&val).map_err(|e| e.to_string())
}

pub fn json_minify(input: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(input.trim()).map_err(|e| format!("Invalid JSON: {}", e))?;
    serde_json::to_string(&val).map_err(|e| e.to_string())
}

pub fn decode_jwt(token: &str) -> Result<String, String> {
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() < 2 {
        return Err("Invalid JWT format".to_string());
    }
    let decode_part = |p: &str| -> Result<serde_json::Value, String> {
        let padded = match p.len() % 4 {
            2 => format!("{}==", p),
            3 => format!("{}=", p),
            _ => p.to_string(),
        };
        let standard = padded.replace('-', "+").replace('_', "/");
        let bytes = BASE64
            .decode(standard)
            .map_err(|e| format!("Base64 error: {}", e))?;
        serde_json::from_slice(&bytes).map_err(|e| format!("JSON error: {}", e))
    };

    let header = decode_part(parts[0])?;
    let payload = decode_part(parts[1])?;
    let combined = serde_json::json!({
        "header": header,
        "payload": payload
    });
    serde_json::to_string_pretty(&combined).map_err(|e| e.to_string())
}

pub fn base64_encode(input: &str) -> String {
    BASE64.encode(input.as_bytes())
}

pub fn base64_decode(input: &str) -> Result<String, String> {
    let bytes = BASE64
        .decode(input.trim())
        .map_err(|e| format!("Base64 decode error: {}", e))?;
    String::from_utf8(bytes).map_err(|e| format!("UTF-8 error: {}", e))
}

pub fn hash_sha256(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

pub fn hash_md5(input: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

#[cfg(test)]
mod keyboard_tests {
    use super::*;

    #[test]
    fn digits_and_punctuation_are_untouched() {
        assert_eq!(fix_keyboard_layout("12,345.50"), "12,345.50");
    }

    #[test]
    fn latin_typed_on_persian_layout_is_converted() {
        assert_eq!(fix_keyboard_layout("sghl"), "سلام");
    }

    #[test]
    fn ascii_punctuation_survives_both_directions() {
        // Persian -> English: the letters must convert, the ASCII brackets must
        // not. Before the fix this produced "sghl P۱O nkdh" ('[' became 'P' and
        // ']' became 'O' because the layout map contains both directions).
        assert_eq!(fix_keyboard_layout("سلام [۱] دنیا"), "sghl [۱] nkdh");
        assert_eq!(fix_keyboard_layout("سلام (تست) دنیا"), "sghl (jsj) nkdh");
        // A real layout mistake still converts.
        assert_eq!(fix_keyboard_layout("sghl"), "سلام");
    }
}
