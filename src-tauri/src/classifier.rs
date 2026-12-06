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

    // 5. Sensitive / OTP (4-8 digits)
    let normalized_digits = normalize_persian_digits(trimmed);
    if (4..=8).contains(&normalized_digits.len())
        && normalized_digits.chars().all(|c| c.is_ascii_digit())
    {
        return (ContentCategory::SensitiveOtp, Some(r#"{"kind":"otp"}"#.to_string()));
    }

    // 6. Code heuristics
    let code_markers = [
        "fn ", "pub fn ", "const ", "let ", "var ", "function ", "import ", "export ",
        "class ", "struct ", "impl ", "SELECT ", "INSERT ", "UPDATE ", "DELETE ",
        "<!DOCTYPE", "<html", "def ", "async def ", "return ", "=>", "package ",
    ];
    if trimmed.contains('\n') && code_markers.iter().any(|m| trimmed.contains(m)) {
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
}
