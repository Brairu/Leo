//! Guarda de privacidade, blocklist e redação LGPD/PII.

use std::sync::OnceLock;

use regex::{Captures, Regex};

pub const REDACTED: &str = "[REDACTED]";

const DEFAULT_BLOCKLIST: &[&str] = &[
    "1password",
    "bitwarden",
    "keepass",
    "keepassxc",
    "lastpass",
    "dashlane",
    "incognito",
    "inprivate",
    "navegação anônima",
    "private browsing",
    "nubank",
    "itaú",
    "itau",
    "bradesco",
    "santander",
    "banco do brasil",
    "caixa",
    "inter",
    "c6 bank",
    "internet banking",
    "whatsapp",
    "telegram",
    "signal",
    "discord",
];

fn re_jwt() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\beyJ[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{6,}\b").unwrap()
    })
}

fn re_api_key() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\b(?:sk-[A-Za-z0-9_-]{12,}|ghp_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}|AKIA[0-9A-Z]{16})\b")
            .unwrap()
    })
}

fn re_query_secret() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)([?&](?:token|password|passwd|pwd|apikey|api_key|secret|access_token)=)([^&\s]+)")
            .unwrap()
    })
}

fn re_email() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap())
}

fn re_cnpj() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b\d{2}\.?\d{3}\.?\d{3}/?\d{4}-?\d{2}\b").unwrap())
}

fn re_cpf() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b\d{3}\.?\d{3}\.?\d{3}-?\d{2}\b").unwrap())
}

fn re_card_candidate() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:\d[ -]?){13,19}\b").unwrap())
}

/// Valida sequência numérica pelo algoritmo de Luhn (13 a 19 dígitos).
pub fn luhn_valid(digits: &str) -> bool {
    let len = digits.len();
    if !(13..=19).contains(&len) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut total = 0u32;
    for (idx, b) in digits.bytes().rev().enumerate() {
        let mut n = (b - b'0') as u32;
        if idx % 2 == 1 {
            n *= 2;
            if n > 9 {
                n -= 9;
            }
        }
        total += n;
    }
    total.is_multiple_of(10)
}

/// Mascara credenciais, tokens, chaves, CPF, CNPJ, e-mails e cartões válidos em Luhn.
pub fn redact_text(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let s = re_jwt().replace_all(text, REDACTED);
    let s = re_api_key().replace_all(&s, REDACTED);
    let s = re_query_secret().replace_all(&s, |caps: &Captures| format!("{}{}", &caps[1], REDACTED));
    let s = re_email().replace_all(&s, REDACTED);
    let s = re_cnpj().replace_all(&s, REDACTED);
    let s = re_cpf().replace_all(&s, REDACTED);
    let s = re_card_candidate().replace_all(&s, |caps: &Captures| {
        let raw = &caps[0];
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if luhn_valid(&digits) {
            REDACTED.to_string()
        } else {
            raw.to_string()
        }
    });
    s.into_owned()
}

pub fn contains_credentials(text: &str) -> bool {
    !text.is_empty() && redact_text(text) != text
}

#[derive(Debug, Clone)]
pub struct PrivacyGuard {
    pub vision_paused: bool,
    blocklist: Vec<String>,
}

impl Default for PrivacyGuard {
    fn default() -> Self {
        Self::new(true)
    }
}

impl PrivacyGuard {
    pub fn new(vision_paused: bool) -> Self {
        Self {
            vision_paused,
            blocklist: DEFAULT_BLOCKLIST.iter().map(|s| s.to_string()).collect(),
        }
    }

    pub fn is_blocked(&self, app_name: &str, window_title: &str) -> bool {
        let haystack = format!("{app_name} {window_title}").to_lowercase();
        self.blocklist.iter().any(|b| haystack.contains(b))
    }

    pub fn toggle_vision(&mut self) -> bool {
        self.vision_paused = !self.vision_paused;
        self.vision_paused
    }
}
