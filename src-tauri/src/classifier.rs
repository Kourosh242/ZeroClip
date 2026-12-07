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

/// Every maximal run of ASCII digits in `text`.
fn digit_runs(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if c.is_ascii_digit() {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            out.push(&text[s..i]);
        }
    }
    if let Some(s) = start {
        out.push(&text[s..]);
    }
    out
}

/// Words that make a 4-5 digit number an actual one-time code rather than a
/// year, a price or an order number. English is matched case-insensitively
/// (the caller lowercases), Persian/Arabic forms are matched as written.
fn has_otp_context(text: &str) -> bool {
    let lower = text.to_lowercase();
    const MARKERS: [&str; 14] = [
        "otp", "code", "رمز", "کد", "پین", "pin", "verification", "verify", "تایید",
        "تأیید", "یکبار", "یک‌بار", "one-time", "one time",
    ];
    MARKERS.iter().any(|m| lower.contains(m))
}

pub fn classify_text(text: &str) -> (ContentCategory, Option<String>) {
    let trimmed = text.trim();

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
        if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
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

    // 5. Sensitive / OTP.
    //
    // A bare 4-8 digit number is not enough: years (`2026`), amounts (`125000`),
    // order numbers and percentages were all classified as OTP and then deleted by
    // the default 60 s auto-burn. A real one-time code is either
    //
    //  * a 6-8 digit run on its own (the usual OTP length), or
    //  * any 4-6 digit run next to OTP wording (`code`, `otp`, `کد`, `رمز`, ...),
    //    which is what a copied "Your verification code: 8351" looks like.
    //
    // A plain 1900-2100 year and numbers with thousand separators never count.
    let normalized_digits = normalize_persian_digits(trimmed);
    let otp_context = has_otp_context(trimmed);
    for run in digit_runs(&normalized_digits) {
        if !(4..=8).contains(&run.len()) {
            continue;
        }
        let is_year = run.len() == 4
            && run
                .parse::<u32>()
                .map(|y| (1900..=2100).contains(&y))
                .unwrap_or(false);
        if is_year {
            continue;
        }
        // A bare run must be the whole clipboard text, otherwise "125000" inside
        // any longer sentence would be burned as a secret.
        let whole = run.len() == normalized_digits.len();
        // A rounded number is a price/amount, not a code: 125000, 500000, 1000000.
        // Real OTPs have no such structure.
        let is_round = run.trim_end_matches('0').len() <= run.len().saturating_sub(3);
        if is_round && !otp_context {
            continue;
        }
        let strong_length = run.len() >= 6;
        if whole && (strong_length || otp_context) {
            return (
                ContentCategory::SensitiveOtp,
                Some(r#"{"kind":"otp"}"#.to_string()),
            );
        }
        if !whole && otp_context && run.len() >= 4 {
            return (
                ContentCategory::SensitiveOtp,
                Some(r#"{"kind":"otp"}"#.to_string()),
            );
        }
    }

    // 6. Code heuristics.
    //
    // A single substring match was far too loose: English prose that happens to
    // contain "wallet", "classic", "importantly" or "return" was labelled Code,
    // because "let ", "class " and "return " were searched as plain substrings.
    // Two cheap guards keep the useful cases:
    //  * keywords must sit on a token boundary (`let ` inside `wallet` does not
    //    count),
    //  * at least two *different* markers must be present, which prose almost never
    //    satisfies but any real snippet does.
    let code_markers = [
        "fn ", "pub fn ", "const ", "let ", "var ", "function ", "import ", "export ",
        "class ", "struct ", "impl ", "SELECT ", "INSERT ", "UPDATE ", "DELETE ",
        "<!DOCTYPE", "<html", "def ", "async def ", "return ", "=>", "package ",
        "#include", "public static", "console.log", "printf(",
    ];
    if trimmed.contains('\n') {
        let hits = code_markers
            .iter()
            .filter(|m| contains_at_token_start(trimmed, m))
            .count();
        if hits >= 2 {
            return (ContentCategory::Code, None);
        }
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
    fn short_codes_need_otp_wording() {
        // A bare 4-5 digit number is ambiguous (year, price, order number) ...
        assert_ne!(classify_text("8351").0, ContentCategory::SensitiveOtp);
        // ... but it is an OTP when the clipboard text says so.
        assert_eq!(
            classify_text("Your verification code: 8351").0,
            ContentCategory::SensitiveOtp
        );
        assert_eq!(classify_text("کد یکبار مصرف: ۴۲۸۱").0, ContentCategory::SensitiveOtp);
        // 6-8 digits stay automatic: that is the usual OTP shape.
        assert_eq!(classify_text("482915").0, ContentCategory::SensitiveOtp);
        assert_eq!(classify_text("12345678").0, ContentCategory::SensitiveOtp);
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
}
