use crate::models::{BankInfo, ContentCategory};
use regex::Regex;
use std::sync::OnceLock;

pub fn normalize_persian_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '۰' => '0',
            '۱' => '1',
            '۲' => '2',
            '۳' => '3',
            '۴' => '4',
            '۵' => '5',
            '۶' => '6',
            '۷' => '7',
            '۸' => '8',
            '۹' => '9',
            '٠' => '0',
            '١' => '1',
            '٢' => '2',
            '٣' => '3',
            '٤' => '4',
            '٥' => '5',
            '٦' => '6',
            '٧' => '7',
            '٨' => '8',
            '٩' => '9',
            _ => c,
        })
        .collect()
}

pub fn luhn_check(digits: &str) -> bool {
    if digits.len() != 16 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut sum = 0u32;
    for (i, ch) in digits.chars().enumerate() {
        let mut d = ch.to_digit(10).unwrap_or(0);
        if i % 2 == 0 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    sum % 10 == 0
}

pub fn lookup_iranian_bank(bin: &str) -> (&'static str, &'static str, &'static str) {
    if bin.starts_with("62198619") {
        return ("BluBank", "بلوبانک", "#06B6D4");
    }
    match &bin[..6.min(bin.len())] {
        "603799" => ("Bank Melli Iran", "بانک ملی ایران", "#F59E0B"),
        "610433" | "991975" => ("Bank Mellat", "بانک ملت", "#EF4444"),
        "621986" => ("Saman Bank", "بانک سامان", "#3B82F6"),
        "502229" | "639347" => ("Bank Pasargad", "بانک پاسارگاد", "#EAB308"),
        "622106" | "639194" | "627884" => ("Parsian Bank", "بانک پارسیان", "#D97706"),
        "585983" | "627353" => ("Bank Tejarat", "بانک تجارت", "#6366F1"),
        "603769" => ("Bank Saderat", "بانک صادرات", "#2563EB"),
        "589210" => ("Bank Sepah", "بانک سپه", "#F97316"),
        "603770" | "639217" => ("Bank Keshavarzi", "بانک کشاورزی", "#16A34A"),
        "628023" => ("Bank Maskan", "بانک مسکن", "#EA580C"),
        "589463" => ("Bank Refah", "بانک رفاه کارگران", "#0284C7"),
        "504172" => ("Bank Resalat", "بانک قرض‌الحسنه رسالت", "#0D9488"),
        "627488" | "502910" => ("Karafarin Bank", "بانک کارآفرین", "#10B981"),
        "505416" => ("Gardeshgari Bank", "بانک گردشگری", "#EC4899"),
        "502806" | "504706" => ("Shahr Bank", "بانک شهر", "#E11D48"),
        "636214" => ("Ayandeh Bank", "بانک آینده", "#8B5CF6"),
        "502938" => ("Dey Bank", "بانک دی", "#0EA5E9"),
        "639346" => ("Sina Bank", "بانک سینا", "#14B8A6"),
        "627760" => ("Post Bank Iran", "پست بانک ایران", "#22C55E"),
        "639599" => ("Ghavamin / Sepah", "قوامین / سپه", "#15803D"),
        "636949" => ("Hekmat Iranian", "حکمت ایرانیان", "#4F46E5"),
        "505785" => ("Iran Zamin", "بانک ایران زمین", "#9333EA"),
        "606373" => ("Mehr Iran", "بانک قرض‌الحسنه مهر ایران", "#059669"),
        _ => ("Iranian Bank", "بانک ایرانی", "#64748B"),
    }
}

pub fn detect_bank_card(text: &str) -> Option<BankInfo> {
    let normalized = normalize_persian_digits(text.trim());

    // Only a text that *is* a card / Sheba number counts. A number inside a
    // message must never replace the message when it is pasted.
    let is_separator = |c: char| {
        c.is_whitespace()
            || matches!(c, '-' | '\u{2013}' | '\u{200C}' | '\u{200E}' | '\u{200F}')
            || ('\u{202A}'..='\u{202E}').contains(&c)
            || ('\u{2066}'..='\u{2069}').contains(&c)
    };
    let normalized: String = normalized
        .chars()
        .map(|c| if is_separator(c) { ' ' } else { c })
        .collect();

    // Check Sheba (IR + 24 digits)
    let compact: String = normalized
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if compact.len() == 26
        && compact.to_uppercase().starts_with("IR")
        && compact[2..].chars().all(|c| c.is_ascii_digit())
    {
        return Some(BankInfo {
            bin: "IR".to_string(),
            name_en: "Iranian Sheba (IBAN)".to_string(),
            name_fa: "شماره شبا (IBAN)".to_string(),
            color: "#10B981".to_string(),
            formatted_card: compact.to_uppercase(),
            raw_card: compact.to_uppercase(),
            is_sheba: true,
        });
    }

    // Check 16-digit card
    if !normalized.chars().all(|c| c.is_ascii_digit() || c == ' ') {
        return None;
    }
    let digits_only: String = normalized.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits_only.len() == 16 && luhn_check(&digits_only) {
        let bin = if digits_only.starts_with("62198619") {
            &digits_only[..8]
        } else {
            &digits_only[..6]
        };
        let (name_en, name_fa, color) = lookup_iranian_bank(bin);
        let formatted = format!(
            "{} - {} - {} - {}",
            &digits_only[0..4],
            &digits_only[4..8],
            &digits_only[8..12],
            &digits_only[12..16]
        );
        return Some(BankInfo {
            bin: bin.to_string(),
            name_en: name_en.to_string(),
            name_fa: name_fa.to_string(),
            color: color.to_string(),
            formatted_card: formatted,
            raw_card: digits_only,
            is_sheba: false,
        });
    }

    None
}

struct Regexes {
    hex: Regex,
    rgb: Regex,
    hsl: Regex,
    jwt: Regex,
}

fn regexes() -> &'static Regexes {
    static R: OnceLock<Regexes> = OnceLock::new();
    R.get_or_init(|| Regexes {
        hex: Regex::new(r"^#([A-Fa-f0-9]{6}|[A-Fa-f0-9]{3}|[A-Fa-f0-9]{8})$").unwrap(),
        rgb: Regex::new(r"^rgba?\(\s*\d{1,3}\s*,\s*\d{1,3}\s*,\s*\d{1,3}\s*(,\s*[\d.]+\s*)?\)$").unwrap(),
        hsl: Regex::new(r"^hsla?\(\s*\d{1,3}\s*,\s*\d{1,3}%\s*,\s*\d{1,3}%\s*(,\s*[\d.]+\s*)?\)$").unwrap(),
        jwt: Regex::new(r"^eyJ[A-Za-z0-9_-]+\.eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*$").unwrap(),
    })
}

/// True when `needle` appears in `haystack` at the start of a token: the previous
/// character must not be a letter or a digit, so `let ` does not match `wallet `
/// and `class ` does not match `classic `. Punctuation-only markers (`=>`,
/// `printf(`) are matched as-is because their first character cannot be part of a
/// word.
fn contains_at_token_start(haystack: &str, needle: &str) -> bool {
    let starts_word = needle
        .chars()
        .next()
        .map(|c| c.is_alphanumeric() || c == '<' || c == '#' || c == 'p')
        .unwrap_or(false);
    if !starts_word {
        return haystack.contains(needle);
    }
    let mut from = 0usize;
    while let Some(pos) = haystack[from..].find(needle) {
        let abs = from + pos;
        let at_word_start = haystack[..abs]
            .chars()
            .next_back()
            .map(|c| !c.is_alphanumeric())
            .unwrap_or(true);
        if at_word_start {
            return true;
        }
        from = abs + needle.len();
    }
    false
}

/// Longer texts are documents, not one-time-code messages.
const OTP_MAX_CHARS: usize = 300;
/// How far (in characters) the number may be from the word that names it.
const OTP_NEAR: usize = 40;

/// Wording that names a code. A number near it is a one-time code unless the
/// text says it is something else (see `is_other_number`).
const STRONG_OTP: [&str; 27] = [
    "otp", "passcode", "one time password", "one time code", "verification code",
    "security code", "login code", "confirmation code", "authentication code",
    "auth code", "کد تایید", "کد تأیید", "کد تائید", "کد ورود", "کد فعال سازی",
    "کد فعالسازی", "کد احراز", "کد امنیتی", "رمز پویا", "رمز دوم", "رمز یکبار",
    "رمز یک بار", "کد یکبار", "کد یک بار", "رمز ورود", "رمز موقت", "کد دوم",
];
/// Everyday words ("order code", "exit code", "email verification"): they count
/// only when they name the number directly. A false match deletes the text.
const WEAK_OTP: [&str; 8] = [
    "code", "pin", "کد", "پین", "رمز", "verification", "2fa", "one-time",
];

/// "invoice 45213", "پلاک 4521", "150000 toman": the number is named by the
/// word before it, or is an amount, so nearby code wording does not make it one.
fn is_other_number(lower: &[char], start: usize, end: usize) -> bool {
    const NOUNS: [&str; 34] = [
        "invoice", "order", "ticket", "price", "cost", "amount", "call", "phone", "tel",
        "plate", "room", "line", "build", "case", "ref", "reference", "account", "tracking",
        "flight", "extension", "سفارش", "فاکتور", "تیکت", "قیمت", "مبلغ", "هزینه", "پلاک",
        "پیگیری", "رهگیری", "واحد", "اتاق", "تماس", "تلفن", "طبقه",
    ];
    const CURRENCIES: [&str; 8] = [
        "toman", "تومان", "تومن", "ریال", "rial", "irr", "usd", "dollars",
    ];
    fn bare(word: &str) -> &str {
        word.trim_matches(|c: char| !c.is_alphanumeric())
    }
    let before: String = lower[..start].iter().collect();
    let after: String = lower[end..].iter().collect();
    let previous = before.split_whitespace().map(bare).rfind(|w| !w.is_empty());
    let next = after.split_whitespace().map(bare).find(|w| !w.is_empty());
    previous.is_some_and(|w| NOUNS.contains(&w)) || next.is_some_and(|w| CURRENCIES.contains(&w))
}

struct Marker {
    start: usize,
    end: usize,
    strong: bool,
}

/// Character ranges of OTP wording, matched as whole words only: `pin` must not
/// match `shopping`, and `کد` must not match `کدام`.
fn otp_marker_spans(lower: &[char]) -> Vec<Marker> {
    // Numbers called a "code" that are not secrets.
    const NOT_SECRET: [&str; 10] = [
        "کد پستی", "کدپستی", "کد ملی", "کد پیگیری", "کد رهگیری", "postal code",
        "zip code", "area code", "error code", "status code",
    ];
    let mut text = lower.to_vec();
    for phrase in NOT_SECRET {
        let p: Vec<char> = phrase.chars().collect();
        let mut i = 0;
        while i + p.len() <= text.len() {
            if text[i..i + p.len()] == p[..] {
                text[i..i + p.len()].fill('_');
            }
            i += 1;
        }
    }
    let mut spans = Vec::new();
    let wordings = STRONG_OTP
        .iter()
        .map(|m| (*m, true))
        .chain(WEAK_OTP.iter().map(|m| (*m, false)));
    for (marker, strong) in wordings {
        let m: Vec<char> = marker.chars().collect();
        for start in 0..text.len().saturating_sub(m.len() - 1) {
            let end = start + m.len();
            if text[start..end] != m[..] {
                continue;
            }
            let free_before = start == 0 || !text[start - 1].is_alphabetic();
            let free_after = end == text.len() || !text[end].is_alphabetic();
            if free_before && free_after {
                spans.push(Marker { start, end, strong });
            }
        }
    }
    spans
}

fn looks_like_year(run: &str) -> bool {
    run.len() == 4 && run.parse::<u32>().is_ok_and(|y| (1900..=2100).contains(&y))
}

fn gap_words(lower: &[char], from: usize, to: usize) -> Vec<String> {
    lower[from..to]
        .iter()
        .collect::<String>()
        .split(|c: char| c.is_whitespace() || ":：=-".contains(c))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// "code is 2041", "کد: 2041", "2041 is your code": nothing but punctuation and
/// linking words between the wording and the number. "code of conduct 2025",
/// "کد سفارش 845213" and "exit code 1005" are not.
fn directly_names(lower: &[char], marker: &Marker, start: usize, end: usize) -> bool {
    let link = |w: &String| matches!(w.as_str(), "is" | "your" | "است" | "شما");
    if end <= marker.start {
        // Number first: a verb has to join them ("4521 کد کالا" is not a code).
        let words = gap_words(lower, end, marker.start);
        let has_verb = words.iter().any(|w| w == "is" || w == "است");
        let google_style =
            words.len() <= 4 && words.first().is_some_and(|w| w == "is") && words.get(1).is_some_and(|w| w == "your");
        return has_verb && (google_style || words.iter().all(link));
    }
    if marker.end > start || !gap_words(lower, marker.end, start).iter().all(link) {
        return false;
    }
    if !lower[marker.start].is_ascii() {
        return true;
    }
    // English qualifies in front: "product code", "source code", "exit code".
    let before: String = lower[..marker.start].iter().collect();
    let words: Vec<&str> = before
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .collect();
    match words.last() {
        None => true,
        Some(&last) => {
            matches!(last, "your" | "the" | "my" | "a" | "is" | "pin" | "this")
                || words.iter().rev().take(3).any(|w| *w == "your")
        }
    }
}

/// A real one-time code is never a year on its own or (without OTP wording) a
/// round amount.
fn is_code_shaped(run: &str, near_marker: bool) -> bool {
    if !(4..=8).contains(&run.len()) {
        return false;
    }
    if !near_marker && looks_like_year(run) {
        return false;
    }
    let is_round = run.trim_end_matches('0').len() <= run.len().saturating_sub(3);
    near_marker || !is_round
}

/// A bare 6 digit number, or a 4-8 digit number right next to OTP wording in a
/// short message. Longer or shorter bare numbers are phone, order or account
/// numbers far more often than codes, and a false match deletes the text.
fn looks_like_otp(trimmed: &str, is_code: bool) -> bool {
    let normalized = normalize_persian_digits(trimmed);
    if !normalized.is_empty() && normalized.chars().all(|c| c.is_ascii_digit()) {
        return normalized.len() == 6 && is_code_shaped(&normalized, false);
    }
    if is_code || normalized.chars().count() > OTP_MAX_CHARS {
        return false;
    }
    // Short vowels (کدِ) must not hide a word boundary.
    let lower: Vec<char> = normalized
        .to_lowercase()
        .chars()
        .filter(|c| !('\u{064B}'..='\u{0655}').contains(c))
        .map(|c| match c {
            '\u{200C}' => ' ',
            'ي' => 'ی',
            'ك' => 'ک',
            _ => c,
        })
        .collect();
    let markers = otp_marker_spans(&lower);
    if markers.is_empty() {
        return false;
    }
    let mut i = 0;
    while i < lower.len() {
        if !lower[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < lower.len() && lower[i].is_ascii_digit() {
            i += 1;
        }
        let run: String = lower[start..i].iter().collect();
        let near = markers.iter().any(|m| {
            directly_names(&lower, m, start, i)
                || (m.strong
                    && !looks_like_year(&run)
                    && start.saturating_sub(m.end) <= OTP_NEAR
                    && m.start.saturating_sub(i) <= OTP_NEAR
                    && !is_other_number(&lower, start, i))
        });
        if near && is_code_shaped(&run, true) {
            return true;
        }
    }
    false
}

/// At least two *different* code markers on token boundaries in a multi-line text.
fn looks_like_code(trimmed: &str) -> bool {
    let code_markers = [
        "fn ", "pub fn ", "const ", "let ", "var ", "function ", "import ", "export ",
        "class ", "struct ", "impl ", "SELECT ", "INSERT ", "UPDATE ", "DELETE ",
        "<!DOCTYPE", "<html", "def ", "async def ", "return ", "=>", "package ",
        "#include", "public static", "console.log", "printf(",
    ];
    trimmed.contains('\n')
        && code_markers
            .iter()
            .filter(|m| contains_at_token_start(trimmed, m))
            .count()
            >= 2
}

/// Metadata of a text that is itself a key or a password.
pub const SECRET_META: &str = r#"{"kind":"secret"}"#;

#[derive(Debug, PartialEq, Eq)]
enum Secret {
    /// The text is the secret: it burns like a one-time code.
    Whole,
    /// A secret sits inside a longer text: blurred and kept out of the Windows
    /// clipboard history, but never deleted.
    Inside,
}

/// Only well-known key formats and clearly labelled passwords. A random password
/// with no label cannot be told apart from ordinary text.
fn detect_secret(trimmed: &str) -> Option<Secret> {
    static R: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (token, prefix, label) = R.get_or_init(|| {
        (
            Regex::new(r"(?:^|[^A-Za-z0-9_-])(sk-[A-Za-z0-9_-]{20,}|(?:sk|rk)_live_[A-Za-z0-9]{16,}|gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{50,}|glpat-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[abprs]-[A-Za-z0-9-]{10,}|npm_[A-Za-z0-9]{36}|hf_[A-Za-z0-9]{30,}|gsk_[A-Za-z0-9]{40,})").unwrap(),
            Regex::new(r#"^(?:(?i:bearer)\s+|[A-Za-z0-9_ ]{0,60}[:=]\s*["']?)?$"#).unwrap(),
            Regex::new(r#"^(?i:password|passwd|passphrase|رمز عبور|گذرواژه|پسورد|کلمه عبور|رمز)\s*[:：=]\s*["']?([^\s"'()]{4,128})["']?;?$"#).unwrap(),
        )
    });

    let pem = trimmed.contains("-----BEGIN ") && trimmed.contains("PRIVATE KEY-----");
    if pem && trimmed.starts_with("-----BEGIN ") && trimmed.ends_with("-----") {
        return Some(Secret::Whole);
    }

    if !trimmed.contains('\n') {
        if let Some(value) = label.captures(trimmed).and_then(|c| c.get(1)) {
            let v = value.as_str();
            let has = |f: fn(char) -> bool| v.chars().any(f);
            let digit = has(|c| c.is_numeric());
            let mixed = v.len() >= 8
                && has(|c| c.is_ascii_uppercase())
                && has(|c| c.is_ascii_lowercase())
                && has(|c| c.is_ascii_punctuation());
            let path = v.starts_with('/') || v.starts_with('~') || v.contains('\\');
            if (digit || mixed) && !path {
                // Burning deletes the text for good, so only an unmistakable
                // password does. `password = input1` is kept, but protected.
                let classes = [
                    has(|c| c.is_lowercase()),
                    has(|c| c.is_uppercase()),
                    digit,
                    has(|c| !c.is_alphanumeric()),
                ]
                .into_iter()
                .filter(|present| *present)
                .count();
                let numeric_only = v.chars().all(|c| c.is_numeric());
                return Some(if numeric_only || (v.len() >= 8 && classes >= 3) {
                    Secret::Whole
                } else {
                    Secret::Inside
                });
            }
        }
    }

    for found in token.captures_iter(trimmed).filter_map(|c| c.get(1)) {
        // "sk-" also starts ordinary CSS class names; a real key has digits.
        if found.as_str().starts_with("sk-") && !found.as_str().chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        let whole = !trimmed.contains('\n')
            && prefix.is_match(&trimmed[..found.start()])
            && matches!(&trimmed[found.end()..], "" | "\"" | "'" | ";" | "\";" | "';");
        return Some(if whole { Secret::Whole } else { Secret::Inside });
    }

    pem.then_some(Secret::Inside)
}

/// Adds `"sensitive":true` to the metadata this module produced.
fn with_sensitive(meta: Option<String>) -> Option<String> {
    let mut value = meta
        .and_then(|m| serde_json::from_str::<serde_json::Value>(&m).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert("sensitive".to_string(), serde_json::Value::Bool(true));
    }
    Some(value.to_string())
}

pub fn classify_text(text: &str) -> (ContentCategory, Option<String>) {
    let trimmed = text.trim();
    match detect_secret(&normalize_persian_digits(trimmed)) {
        Some(Secret::Whole) => (
            ContentCategory::SensitiveOtp,
            Some(SECRET_META.to_string()),
        ),
        Some(Secret::Inside) => {
            let (category, meta) = classify_shape(trimmed);
            (category, with_sensitive(meta))
        }
        None => classify_shape(trimmed),
    }
}

fn classify_shape(trimmed: &str) -> (ContentCategory, Option<String>) {

    // 1. Bank Card / Sheba
    if let Some(bank) = detect_bank_card(trimmed) {
        let meta = serde_json::to_string(&bank).ok();
        return (ContentCategory::BankCard, meta);
    }

    // 2. Color (#HEX, rgb(), hsl()) - fully anchored so sentences are not mistaken for colors
    let re = regexes();
    if re.hex.is_match(trimmed) || re.rgb.is_match(trimmed) || re.hsl.is_match(trimmed) {
        return (ContentCategory::Color, None);
    }

    // 3. JSON / JWT
    if re.jwt.is_match(trimmed) {
        return (ContentCategory::JsonJwt, Some(r#"{"kind":"jwt"}"#.to_string()));
    }
    if (trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        // Only the syntax is checked: building a `Value` from untrusted text is
        // what let a crafted clipboard overflow the stack (RUSTSEC-2026-0650).
        if serde_json::from_str::<serde::de::IgnoredAny>(trimmed).is_ok() {
            return (ContentCategory::JsonJwt, Some(r#"{"kind":"json"}"#.to_string()));
        }
    }

    // 4. Link
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("mailto:")
    {
        if !trimmed.contains('\n') && !trimmed.contains(' ') {
            return (ContentCategory::Link, None);
        }
    }

    // 5. Sensitive / OTP. A false positive here deletes the user's text after the
    //    auto-burn delay, so the rules are deliberately narrow.
    let is_code = looks_like_code(trimmed);
    if looks_like_otp(trimmed, is_code) {
        return (
            ContentCategory::SensitiveOtp,
            Some(r#"{"kind":"otp"}"#.to_string()),
        );
    }

    // 6. Code.
    if is_code {
        return (ContentCategory::Code, None);
    }

    (ContentCategory::Text, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_starting_like_a_color_are_text() {
        let (c, _) = classify_text("rgb(1,2,3) is the color I told you about, please reply");
        assert_eq!(c, ContentCategory::Text);
        let (c, _) = classify_text("hsl(10, 20%, 30%) and more words");
        assert_eq!(c, ContentCategory::Text);
    }

    #[test]
    fn real_colors_are_detected() {
        for v in ["#fff", "#A1B2C3", "rgb(1, 2, 3)", "rgba(1,2,3,0.5)", "hsl(10, 20%, 30%)"] {
            assert_eq!(classify_text(v).0, ContentCategory::Color, "{}", v);
        }
    }

    #[test]
    fn otp_and_link_still_work() {
        assert_eq!(classify_text("482915").0, ContentCategory::SensitiveOtp);
        assert_eq!(classify_text("https://example.com/a").0, ContentCategory::Link);
    }

    #[test]
    fn years_and_prices_are_not_otp() {
        // These were all treated as OTP and destroyed by the 60 s auto-burn.
        for v in ["2026", "1404", "125000", "1,250,000", "500000", "1000000"] {
            let (c, _) = classify_text(v);
            assert_ne!(c, ContentCategory::SensitiveOtp, "{} must not be OTP", v);
        }
        // A code-shaped 6-digit number still is one.
        assert_eq!(classify_text("482915").0, ContentCategory::SensitiveOtp);
    }

    #[test]
    fn year_shaped_codes_need_direct_wording() {
        for t in ["Your code is 2041", "کد: 1999", "2041 is your code"] {
            assert_eq!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
        for t in ["code of conduct 2025", "کد تخفیف نوروز 1999"] {
            assert_ne!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
    }

    #[test]
    fn short_codes_need_otp_wording() {
        // A bare 4-5 digit number is ambiguous (year, price, order number) ...
        assert_ne!(classify_text("8351").0, ContentCategory::SensitiveOtp);
        // ... but it is an OTP when the clipboard text says so.
        assert_eq!(
            classify_text("Your verification code: 8351").0,
            ContentCategory::SensitiveOtp
        );
        assert_eq!(
            classify_text("کد یکبار مصرف: ۴۲۸۱").0,
            ContentCategory::SensitiveOtp
        );
        // 6 digits stay automatic: that is the usual OTP shape.
        assert_eq!(classify_text("482915").0, ContentCategory::SensitiveOtp);
        // 7-8 bare digits are phone numbers far more often than codes.
        assert_ne!(classify_text("12345678").0, ContentCategory::SensitiveOtp);
        // Numbers inside prose are not burned unless the wording says "code".
        assert_ne!(
            classify_text("Order 482915 was shipped").0,
            ContentCategory::SensitiveOtp
        );
    }

    #[test]
    fn prose_is_not_code() {
        // "wallet" and an email-style sentence used to be labelled Code.
        let mail = "Hi,\nPlease send the wallet address before Friday.\nThanks";
        assert_ne!(classify_text(mail).0, ContentCategory::Code, "{:?}", mail);
        let prose = "I need to return the package and import the photos";
        assert_ne!(classify_text(prose).0, ContentCategory::Code);
        // A real snippet still is code (several markers on their own tokens).
        let code = "fn main() {\n    let x = 1;\n    return x;\n}";
        assert_eq!(classify_text(code).0, ContentCategory::Code);
    }

    #[test]
    fn a_card_number_inside_a_message_keeps_the_message() {
        for t in [
            "لطفا به کارت 6037-9912-3456-7893 واریز کن به نام علی",
            "date 20261223 ref 44000003",
            "invoice 20261223 amount 1250000 id 0",
        ] {
            assert_eq!(classify_text(t).0, ContentCategory::Text, "{t}");
        }
        for t in ["6037991234567893", " ۶۰۳۷ ۹۹۱۲ ۳۴۵۶ ۷۸۹۳\n", "6037 - 9912 - 3456 - 7893"] {
            assert_eq!(classify_text(t).0, ContentCategory::BankCard, "{t}");
        }
    }

    #[test]
    fn ordinary_text_is_never_burned() {
        for t in [
            "shopping list: meet at 4521 Elm street tomorrow, bring documents",
            "Please decode this file and check build 48213 before the meeting",
            "کدام اتاق؟ جلسه ساعت 10 در ساختمان 2150 است",
            "const code = 1;\nlet port = 8080;\nreturn code;",
            "کد پستی ۳۳۴۵۶",
            "کد پیگیری: 123456",
            "HTTP error code 50312",
            "با تایید مدیر، سفارش 48213 ارسال شد",
            "یکبار دیگر ساعت 1430 زنگ بزن",
            "At one time we had 4521 members",
        ] {
            assert_ne!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
        for t in [
            "8351 is your code",
            "بانک ملت\nخرید\nمبلغ 1,500,000\nرمز 482915\nزمان 12:30",
            "رمزِ پویا: ۵۸۲۱۷",
        ] {
            assert_eq!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
    }
}

#[cfg(test)]
mod hardening_tests {
    #[test]
    fn crafted_json_cannot_overflow_the_monitor_stack() {
        // RUSTSEC-2026-0650: nesting hidden inside serde_json's private marker.
        let mut nested = "1".to_string();
        for _ in 0..60 {
            let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
                .replace('\\', "\\u005c")
                .replace('"', "\\u0022");
            nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
        }
        // A spawned thread has the same stack size as the clipboard monitor.
        std::thread::spawn(move || {
            super::classify_text(&nested);
        })
        .join()
        .unwrap();
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;

    #[test]
    fn a_bare_phone_number_is_not_a_code() {
        for text in ["88776655", "1234567"] {
            assert_eq!(classify_text(text).0, ContentCategory::Text, "{text}");
        }
        assert_eq!(classify_text("482913").0, ContentCategory::SensitiveOtp);
        assert_eq!(
            classify_text("رمز پویا: 88776655").0,
            ContentCategory::SensitiveOtp
        );
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn a_number_that_is_merely_near_code_wording_is_kept() {
        for t in [
            "Email verification for order 84521 is done",
            "Your verification for invoice 45213 failed",
            "OTP service price 150000 toman",
            "برای کد امنیتی درب، پلاک 4521 مراجعه کنید",
            "2fa setup ticket 77812",
            "sms verification: call 88776655",
        ] {
            assert_ne!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
        for t in [
            "Your verification code for order 84521 is 9137",
            "Verification: 8351",
        ] {
            assert_eq!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
    }

    #[test]
    fn a_weak_labelled_password_is_protected_but_never_burned() {
        for t in ["password = input1", "password: str2", "password: abc12345"] {
            let (category, meta) = classify_text(t);
            assert_ne!(category, ContentCategory::SensitiveOtp, "{t}");
            assert!(meta.unwrap().contains("\"sensitive\":true"), "{t}");
        }
        assert_eq!(classify_text("رمز: 1234").0, ContentCategory::SensitiveOtp);
    }

    #[test]
    fn everyday_numbers_with_a_code_word_are_kept() {
        for t in [
            "کد محصول: 45821", "کد سفارش شما 845213", "کد پرسنلی: 40213", "کد تخفیف: 5000",
            "کد درس 1215012", "exit code 1005", "product code 8842", "source code line 4521",
            "کد اشتراک: 123456", "شماره فاکتور 4521 کد کالا 7788", "Please pin message 4521",
            "QR code size 1024",
        ] {
            assert_ne!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
    }

    #[test]
    fn real_code_messages_are_still_found() {
        for t in [
            "code: 4521", "Your Google code is 482913", "PIN: 4821", "PIN code 4821",
            "کد شما: 45213", "کد تأیید شما: 45213", "کد فعال‌سازی شما 45213",
            "رمز دوم پویای شما\nرمز: 123456", "G-482913 is your verification code",
            "482913 is your Acme code",
        ] {
            assert_eq!(classify_text(t).0, ContentCategory::SensitiveOtp, "{t}");
        }
    }

    #[test]
    fn keys_and_labelled_passwords_are_secrets() {
        let body = "a1B2".repeat(10);
        let github = format!("{}{}", "gh", format!("p_{body}"));
        let openai = format!("{}{body}", "sk-proj-");
        for t in [
            github.clone(),
            openai.clone(),
            format!("OPENAI_API_KEY={openai}"),
            "password: Xy9!kLm2#qP".to_string(),
            "رمز عبور: Ab12cd34".to_string(),
        ] {
            assert_eq!(classify_text(&t).0, ContentCategory::SensitiveOtp, "{t}");
        }
        // Inside a longer text: marked, never burned.
        let (category, meta) = classify_text(&format!("# config\nTOKEN={github}\nDEBUG=1"));
        assert_ne!(category, ContentCategory::SensitiveOtp);
        assert!(meta.unwrap().contains("\"sensitive\":true"));
        for t in [
            "password: string", "password=os.getenv(\"P1\")", "pwd: /home/u1",
            "sk-fading-circle-container-wrapper", "Enter your password",
        ] {
            let (category, meta) = classify_text(t);
            assert_ne!(category, ContentCategory::SensitiveOtp, "{t}");
            assert!(meta.is_none(), "{t}");
        }
    }
}
