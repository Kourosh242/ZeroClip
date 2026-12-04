import { ContentCategory } from "../types";

const PERSIAN_ARABIC_REGEX = /[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF]/g;
const LATIN_REGEX = /[A-Za-z]/g;

export function detectTextDirection(
  text: string,
  category: ContentCategory
): "rtl" | "ltr" {
  if (
    category === "code" ||
    category === "link" ||
    category === "color" ||
    category === "bank_card" ||
    category === "json_jwt"
  ) {
    return "ltr";
  }
  const faMatches = text.match(PERSIAN_ARABIC_REGEX)?.length ?? 0;
  const enMatches = text.match(LATIN_REGEX)?.length ?? 0;
  return faMatches >= enMatches && faMatches > 0 ? "rtl" : "ltr";
}

export function getFontClass(
  text: string,
  category: ContentCategory
): string {
  if (
    category === "code" ||
    category === "color" ||
    category === "bank_card" ||
    category === "json_jwt"
  ) {
    return "font-mono";
  }
  return detectTextDirection(text, category) === "rtl"
    ? "font-persian"
    : "font-sans";
}
