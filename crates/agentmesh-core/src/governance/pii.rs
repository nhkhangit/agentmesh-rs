//! Feature #10: Bidirectional PII & Secret Redaction Guardrail (zero-regex deterministic engine).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionReport {
    pub sanitized: String,
    pub redactions: usize,
    pub categories: Vec<String>,
}

pub fn redact_pii_and_secrets(input: &str) -> RedactionReport {
    let mut categories = Vec::new();
    let mut total = 0_usize;

    let (s1, c1) = redact_emails(input);
    if c1 > 0 {
        total += c1;
        categories.push("email".into());
    }

    let (s2, c2) = redact_prefixed_secrets(&s1);
    if c2 > 0 {
        total += c2;
        categories.push("api_secret".into());
    }

    let (s3, c3) = redact_jwts(&s2);
    if c3 > 0 {
        total += c3;
        categories.push("jwt".into());
    }

    let (s4, c4) = redact_cards_and_phones(&s3);
    if c4 > 0 {
        total += c4;
        categories.push("pan_or_phone".into());
    }

    RedactionReport {
        sanitized: s4,
        redactions: total,
        categories,
    }
}

fn is_email_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+')
}

fn redact_emails(input: &str) -> (String, usize) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut count = 0_usize;
    let mut i = 0_usize;

    while i < bytes.len() {
        if bytes[i] == b'@' {
            // Find start of local part backwards in `out`
            let mut local_len = 0_usize;
            while local_len < out.len() {
                let b = out.as_bytes()[out.len() - 1 - local_len];
                if is_email_char(b) {
                    local_len += 1;
                } else {
                    break;
                }
            }
            let mut end = i + 1;
            let mut has_dot = false;
            while end < bytes.len() && (is_email_char(bytes[end])) {
                if bytes[end] == b'.' {
                    has_dot = true;
                }
                end += 1;
            }
            if local_len >= 1 && has_dot && end > i + 3 {
                out.truncate(out.len() - local_len);
                out.push_str("[REDACTED_EMAIL]");
                count += 1;
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, count)
}

fn redact_prefixed_secrets(input: &str) -> (String, usize) {
    let prefixes = ["sk-", "ghp_", "AKIA", "xoxb-", "am_live_"];
    let mut count = 0_usize;
    let mut tokens = Vec::new();
    for part in input.split_inclusive(char::is_whitespace) {
        let trimmed = part.trim_end();
        let ws = &part[trimmed.len()..];
        let matched = prefixes
            .iter()
            .any(|p| trimmed.starts_with(p) && trimmed.len() >= p.len() + 8);
        if matched {
            count += 1;
            tokens.push(format!("[REDACTED_SECRET]{ws}"));
        } else {
            tokens.push(part.to_string());
        }
    }
    (tokens.concat(), count)
}

fn redact_jwts(input: &str) -> (String, usize) {
    let mut count = 0_usize;
    let mut tokens = Vec::new();
    for part in input.split_inclusive(char::is_whitespace) {
        let trimmed = part.trim_end();
        let ws = &part[trimmed.len()..];
        if trimmed.starts_with("eyJ") && trimmed.split('.').count() == 3 && trimmed.len() > 24 {
            count += 1;
            tokens.push(format!("[REDACTED_JWT]{ws}"));
        } else {
            tokens.push(part.to_string());
        }
    }
    (tokens.concat(), count)
}

fn redact_cards_and_phones(input: &str) -> (String, usize) {
    let mut count = 0_usize;
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0_usize;

    while i < chars.len() {
        if chars[i].is_ascii_digit()
            || (chars[i] == '+' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut digits = String::new();
            while i < chars.len()
                && (chars[i].is_ascii_digit() || matches!(chars[i], '-' | ' ' | '+'))
            {
                if chars[i].is_ascii_digit() {
                    digits.push(chars[i]);
                }
                i += 1;
            }
            if (13..=19).contains(&digits.len()) && luhn_valid(&digits) {
                out.push_str("[REDACTED_PAN]");
                count += 1;
                continue;
            }
            if (9..=15).contains(&digits.len())
                && (chars[start] == '+' || digits.starts_with("09") || digits.starts_with("555"))
            {
                out.push_str("[REDACTED_PHONE]");
                count += 1;
                continue;
            }
            for &c in &chars[start..i] {
                out.push(c);
            }
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    (out, count)
}

fn luhn_valid(digits: &str) -> bool {
    let mut sum = 0_u32;
    let mut dbl = false;
    for b in digits.bytes().rev() {
        let mut d = (b - b'0') as u32;
        if dbl {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
        dbl = !dbl;
    }
    sum.is_multiple_of(10)
}
