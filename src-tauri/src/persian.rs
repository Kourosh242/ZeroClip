use base64::{
    alphabet,
    engine::{
        general_purpose::STANDARD as BASE64, DecodePaddingMode, GeneralPurpose,
        GeneralPurposeConfig,
    },
    Engine,
};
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
        .replace('ۀ', "هٔ");

    // Only spaces and tabs are touched: joining across a line break would merge
    // two lines. Leading indentation is left as it is.
    let spaces_re = Regex::new(r"(\S)[ \t]{2,}").unwrap();
    s = spaces_re.replace_all(&s, "${1} ").to_string();

    // Fix common ZWNJ prefixes/suffixes
    let zwnj = "\u{200C}";
    let mi_re = Regex::new(r"(^|\s)(ن?می)[ \t]+([^\s]+)").unwrap();
    // "می" is also a word (wine): join only when the next word ends like a verb.
    s = mi_re
        .replace_all(&s, |c: &regex::Captures| {
            let next = c[3].trim_end_matches(['.', '،', '؛', ':', '!', '؟', '?', ',', ')', '»']);
            if next.ends_with(['م', 'ی', 'د', 'ت', 'ه', 'ن']) {
                format!("{}{}{}{}", &c[1], &c[2], zwnj, &c[3])
            } else {
                c[0].to_string()
            }
        })
        .to_string();

    let ha_re = Regex::new(
        r"([^\s]+)[ \t]+(ها|های|هایی|هایم|هایت|هایش|هایمان|هایتان|هایشان)($|[\s.،؛:!؟?)\]»])",
    )
    .unwrap();
    s = ha_re.replace_all(&s, format!("$1{}$2$3", zwnj)).to_string();

    s.trim().to_string()
}

/// Folds the differences a Persian user does not see as different: Arabic vs
/// Persian yeh/kaf, Persian vs Latin digits, ZWNJ, short vowels, letter case.
pub fn normalize_for_search(input: &str) -> String {
    crate::classifier::normalize_persian_digits(input)
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\u{200C}' | '\u{0640}' | '\u{064B}'..='\u{0652}'))
        .map(|c| match c {
            'ي' | 'ى' => 'ی',
            'ك' => 'ک',
            _ => c,
        })
        .collect()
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

    // Caps Lock on: every letter is uppercase, which would map to diacritics.
    // Mixed case stays as typed, because Shift+letter is a real Persian key.
    let letters: Vec<char> = input.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let lowered;
    let input = if letters.len() >= 2 && letters.iter().all(|c| c.is_ascii_uppercase()) {
        lowered = input.to_ascii_lowercase();
        lowered.as_str()
    } else {
        input
    };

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

const JSON_MAX_DEPTH: usize = 256;

/// Re-indents (or minifies) JSON by moving whitespace only. Numbers, strings and
/// key order stay byte-for-byte as they were: going through a parsed value would
/// round large numbers and sort the keys.
fn reformat_json(input: &str, pretty: bool) -> Result<String, String> {
    let src = input.trim();
    serde_json::from_str::<serde::de::IgnoredAny>(src)
        .map_err(|e| format!("Invalid JSON: {}", e))?;

    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        for _ in 0..depth {
            out.push_str("  ");
        }
    };
    let mut out = String::with_capacity(src.len());
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                while chars.peek().is_some_and(|n| n.is_whitespace()) {
                    chars.next();
                }
                let close = if c == '{' { '}' } else { ']' };
                if chars.peek() == Some(&close) {
                    out.push(close);
                    chars.next();
                    continue;
                }
                depth += 1;
                if depth > JSON_MAX_DEPTH {
                    return Err("JSON is nested too deeply".to_string());
                }
                if pretty {
                    newline(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                if pretty {
                    newline(&mut out, depth);
                }
                out.push(c);
            }
            ',' => {
                out.push(c);
                if pretty {
                    newline(&mut out, depth);
                }
            }
            ':' => {
                out.push(c);
                if pretty {
                    out.push(' ');
                }
            }
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    Ok(out)
}

pub fn json_prettify(input: &str) -> Result<String, String> {
    reformat_json(input, true)
}

pub fn json_minify(input: &str) -> Result<String, String> {
    reformat_json(input, false)
}

pub fn decode_jwt(token: &str) -> Result<String, String> {
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() < 2 {
        return Err("Invalid JWT format".to_string());
    }
    let decode_part = |p: &str| -> Result<String, String> {
        let padded = match p.len() % 4 {
            2 => format!("{}==", p),
            3 => format!("{}=", p),
            _ => p.to_string(),
        };
        let standard = padded.replace('-', "+").replace('_', "/");
        let bytes = BASE64
            .decode(standard)
            .map_err(|e| format!("Base64 error: {}", e))?;
        let text = String::from_utf8(bytes).map_err(|e| format!("UTF-8 error: {}", e))?;
        // Each part must be JSON on its own before the two are combined.
        serde_json::from_str::<serde::de::IgnoredAny>(&text)
            .map_err(|e| format!("JSON error: {}", e))?;
        Ok(text)
    };

    let header = decode_part(parts[0])?;
    let payload = decode_part(parts[1])?;
    json_prettify(&format!(r#"{{"header":{header},"payload":{payload}}}"#))
}

pub fn base64_encode(input: &str) -> String {
    BASE64.encode(input.as_bytes())
}

pub fn base64_decode(input: &str) -> Result<String, String> {
    // Accept what real sources produce: line-wrapped (MIME), URL-safe, unpadded.
    let compact: String = input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            _ => c,
        })
        .collect();
    let lenient = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    let bytes = lenient
        .decode(compact)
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

    #[test]
    fn json_tools_keep_numbers_and_key_order() {
        let src = r#"{"z":1,"a":12345678901234567890123,"m":0.1000000000000000000001,"s":"a, {b}: \" c","e":{ },"l":[1,2]}"#;
        let pretty = json_prettify(src).unwrap();
        assert!(pretty.starts_with("{\n  \"z\": 1,\n  \"a\": 12345678901234567890123,"));
        assert!(pretty.contains("\"e\": {},"));
        assert_eq!(json_minify(&pretty).unwrap(), src.replace("{ }", "{}"));
        assert!(json_prettify("{oops}").is_err());
    }

    #[test]
    fn persian_fix_never_joins_lines() {
        assert_eq!(fix_persian_text("من می\nروم"), "من می\nروم");
        assert_eq!(fix_persian_text("کتاب\nها"), "کتاب\nها");
        assert_eq!(fix_persian_text("می روم و    کتاب ها."), "می\u{200C}روم و کتاب\u{200C}ها.");
    }

    #[test]
    fn mi_is_joined_only_before_a_verb() {
        assert_eq!(fix_persian_text("جام می ناب"), "جام می ناب");
        assert_eq!(fix_persian_text("نمی دانم."), "نمی\u{200C}دانم.");
    }

    #[test]
    fn caps_lock_and_loose_base64_work() {
        assert_eq!(fix_keyboard_layout("SGHL"), "سلام");
        for s in ["c2FsYW0=", "c2FsYW0", "c2Fs\nYW0="] {
            assert_eq!(base64_decode(s).unwrap(), "salam", "{s}");
        }
    }

    #[test]
    fn search_folds_arabic_letters_and_digits() {
        assert_eq!(normalize_for_search("شماره ۱۲۳ علي ك"), normalize_for_search("شماره 123 علی ک"));
    }
}
