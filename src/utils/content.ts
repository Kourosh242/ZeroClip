import { ClipboardItem } from "../types";

// A card number or Sheba written inside ordinary text, with any digit script.
// Digits may be grouped as "6037 9912", "6037-9912" or "6037 - 9912".
const CARD_OR_SHEBA =
  /(?:\d(?: ?[-–] ?| )?){15}\d|IR[ -]?(?:\d(?: ?[-–] ?| )?){24}/i;
// Invisible direction marks are common inside Persian text.
const INVISIBLE = /[\u200c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g;

const toLatinDigits = (text: string) =>
  text.replace(/[۰-۹٠-٩]/g, (d) => String(d.charCodeAt(0) & 0xf));

/** A text derived from a secret: the back end flags it, or gave it a burn timer. */
function fromSecret(item: ClipboardItem): boolean {
  if (item.expires_at != null) return true;
  if (!item.metadata) return false;
  try {
    return JSON.parse(item.metadata)?.sensitive === true;
  } catch {
    return false;
  }
}

/** What screen-share mode blurs: card numbers, codes, tokens and pictures. */
export function isSensitiveContent(item: ClipboardItem): boolean {
  if (fromSecret(item)) return true;
  switch (item.category) {
    case "bank_card":
    case "sensitive_otp":
    case "json_jwt":
    case "image":
      return true;
    default:
      return CARD_OR_SHEBA.test(
        toLatinDigits(item.content).replace(INVISIBLE, "")
      );
  }
}

export function isWebLink(text: string): boolean {
  return /^\s*https?:\/\/\S+\s*$/i.test(text);
}
