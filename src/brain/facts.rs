//! Extrator de fatos semânticos em português do Brasil (triplas Sujeito-Predicado-Objeto
//! com polaridade `HAS`/`NOT_HAS` para memória PolarMem e contexto da IA).

use std::sync::OnceLock;

use regex::Regex;

use crate::perception::redact_text;

#[derive(Debug, Clone, PartialEq)]
pub struct FactTriple {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f32,
    /// `+1` = HAS (afirmação), `-1` = NOT_HAS (negação explícita)
    pub polarity: i8,
}

impl FactTriple {
    pub fn format_human(&self) -> String {
        if self.polarity < 0 {
            format!("{} NÃO {} {}", self.subject, self.predicate, self.object)
        } else {
            format!("{} {} {}", self.subject, self.predicate, self.object)
        }
    }
}

fn clean_object(raw: &str) -> String {
    let trimmed = raw
        .trim()
        .trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '"' | '\''))
        .trim();
    // Cortar conectivos tardios comuns para manter objeto conciso
    let cut = trimmed
        .split(" e eu ")
        .next()
        .unwrap_or(trimmed)
        .split(" porque ")
        .next()
        .unwrap_or(trimmed)
        .trim();
    let safe = redact_text(cut);
    let limited: String = safe.chars().take(64).collect();
    limited.trim().to_string()
}

struct FactRule {
    regex: Regex,
    predicate: &'static str,
    confidence: f32,
    polarity: i8,
}

fn rules() -> &'static [FactRule] {
    static RULES: OnceLock<Vec<FactRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            // Negação deve ser avaliada antes da afirmação
            FactRule {
                regex: Regex::new(
                    r"(?i)\b(?:eu\s+)?(?:não|nao)\s+(?:gosto|curto)\s+de\s+([^\n.,!?]+)|\bodeio\s+([^\n.,!?]+)",
                )
                .unwrap(),
                predicate: "gosta_de",
                confidence: 0.90,
                polarity: -1,
            },
            FactRule {
                regex: Regex::new(
                    r"(?i)\b(?:meu\s+nome\s+[eé]|me\s+chamo)\s+([A-Za-zÀ-ÿ][A-Za-zÀ-ÿ\s]{1,36})",
                )
                .unwrap(),
                predicate: "nome",
                confidence: 0.95,
                polarity: 1,
            },
            FactRule {
                regex: Regex::new(
                    r"(?i)\b(?:eu\s+)?(?:gosto\s+de|adoro|curto)\s+([^\n.,!?]+)",
                )
                .unwrap(),
                predicate: "gosta_de",
                confidence: 0.88,
                polarity: 1,
            },
            FactRule {
                regex: Regex::new(
                    r"(?i)\b(?:eu\s+)?(?:trabalho\s+com|programo\s+em|estudo)\s+([^\n.,!?]+)",
                )
                .unwrap(),
                predicate: "trabalha_com",
                confidence: 0.85,
                polarity: 1,
            },
            FactRule {
                regex: Regex::new(r"(?i)\b(?:eu\s+)?moro\s+em\s+([^\n.,!?]+)").unwrap(),
                predicate: "mora_em",
                confidence: 0.85,
                polarity: 1,
            },
        ]
    })
}

/// Extrai triplas semânticas a partir de uma frase em português, aplicando `redact_text`.
pub fn extract_facts_pt(text: &str) -> Vec<FactTriple> {
    let mut out = Vec::new();
    let lower_full = text.to_lowercase();

    for rule in rules() {
        for cap in rule.regex.captures_iter(text) {
            let raw_match = (1..cap.len())
                .find_map(|idx| cap.get(idx))
                .map(|m| m.as_str())
                .unwrap_or("");
            let obj = clean_object(raw_match);
            if obj.len() < 2 || obj == "[REDACTED]" {
                continue;
            }
            // Evitar falso positivo de "gosto de X" quando a frase inteira tinha "não gosto de X"
            if rule.predicate == "gosta_de" && rule.polarity == 1 {
                let obj_l = obj.to_lowercase();
                if lower_full.contains(&format!("não gosto de {obj_l}"))
                    || lower_full.contains(&format!("nao gosto de {obj_l}"))
                    || lower_full.contains(&format!("não curto {obj_l}"))
                    || lower_full.contains(&format!("nao curto {obj_l}"))
                {
                    continue;
                }
            }
            let triple = FactTriple {
                subject: "usuario".to_string(),
                predicate: rule.predicate.to_string(),
                object: obj,
                confidence: rule.confidence,
                polarity: rule.polarity,
            };
            if !out.iter().any(|existing: &FactTriple| {
                existing.predicate == triple.predicate
                    && existing.object.eq_ignore_ascii_case(&triple.object)
                    && existing.polarity == triple.polarity
            }) {
                out.push(triple);
            }
        }
    }
    out
}
