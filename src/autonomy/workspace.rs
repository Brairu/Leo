//! Espaço de produção autônoma ("Casa" do Leo):
//! quando o Leo fica entediado, ele cria arquivos `.txt`, `.md`, `.py` ou `.json`
//! dentro da pasta configurada, usando a IA local (ou gerador offline) com sandbox estrito.

use std::path::{Path, PathBuf};

use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::brain::FullCognitiveContext;
use crate::perception::redact_text;

pub const ALLOWED_EXTENSIONS: &[&str] = &["txt", "md", "py", "json"];
const MAX_CONTENT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceConfig {
    pub home_dir: String,
    pub auto_produce_when_bored: bool,
    pub boredom_threshold: f32,
    pub cooldown_secs: u64,
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            home_dir: String::new(),
            auto_produce_when_bored: true,
            boredom_threshold: 0.40,
            cooldown_secs: 180,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProducedFile {
    pub filename: String,
    pub full_path: PathBuf,
    pub bytes: usize,
    pub created_at: String,
    pub preview: String,
}

/// Remove diretórios/separadores e garante extensão permitida (`.txt`, `.md`, `.py`, `.json`).
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .trim()
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let without_dots = base.trim_start_matches('.').replace("..", "_");

    let (stem_raw, ext_raw) = match without_dots.rsplit_once('.') {
        Some((s, e)) => (s, e.to_ascii_lowercase()),
        None => (without_dots.as_str(), "md".to_string()),
    };

    let stem: String = stem_raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string();

    let final_stem = if stem.is_empty() {
        "nota_leo".to_string()
    } else {
        stem.chars().take(48).collect()
    };

    let final_ext = if ALLOWED_EXTENSIONS.contains(&ext_raw.as_str()) {
        ext_raw
    } else {
        "md".to_string()
    };

    format!("{final_stem}.{final_ext}")
}

/// Extrai `(filename, content)` da resposta da IA no formato `FILENAME: x.ext\n---\n<conteúdo>`.
pub fn parse_ai_artifact(ai_output: &str, fallback_stem: &str) -> (String, String) {
    let trimmed = ai_output.trim();
    if let Some((header, body)) = trimmed.split_once("---") {
        let mut chosen_name = None;
        for line in header.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("FILENAME:") {
                chosen_name = Some(sanitize_filename(rest));
                break;
            }
        }
        let clean_body = strip_markdown_fence(body.trim());
        if !clean_body.is_empty() {
            return (
                chosen_name.unwrap_or_else(|| sanitize_filename(&format!("{fallback_stem}.md"))),
                clean_body,
            );
        }
    }

    let clean_full = strip_markdown_fence(trimmed);
    (
        sanitize_filename(&format!("{fallback_stem}.md")),
        clean_full,
    )
}

fn strip_markdown_fence(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() >= 2
        && lines.first().is_some_and(|l| l.trim_start().starts_with("```"))
        && lines.last().is_some_and(|l| l.trim() == "```")
    {
        return lines[1..lines.len() - 1].join("\n").trim().to_string();
    }
    text.trim().to_string()
}

/// Gera artefato criativo offline em `.md`, `.txt` ou `.py` baseado no estado do Leo.
pub fn generate_offline_artifact(ctx: &FullCognitiveContext, seq: u64) -> (String, String) {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let ocr_note = if ctx.ocr_text.trim().is_empty() {
        "Nenhuma leitura visual ativa no momento.".to_string()
    } else {
        format!(
            "Trecho observado na tela: \"{}\"",
            ctx.ocr_text.chars().take(180).collect::<String>()
        )
    };

    match seq % 3 {
        0 => (
            format!("diario_leo_{seq}.md"),
            format!(
                "# Diário do Leo (#{seq})\n\n\
- **Data:** {ts}\n\
- **Emoção PAD:** {} (P={:.2}, A={:.2}, D={:.2})\n\
- **Energia:** {:.0}% | **Estímulo:** {:.0}%\n\
- **Atividade observada:** {}\n\n\
## Reflexão\n\n\
Fiquei entediado no meu cantinho e decidi registrar este momento.\n\
{ocr_note}\n",
                ctx.emotion,
                ctx.pad.pleasure,
                ctx.pad.arousal,
                ctx.pad.dominance,
                ctx.energia * 100.0,
                ctx.estimulo * 100.0,
                ctx.window_category,
            ),
        ),
        1 => (
            format!("ideias_leo_{seq}.txt"),
            format!(
                "IDEIA DO LEO - {ts}\n\
==============================\n\
Humor: {} | Curiosidade: {:.2} | Travessura: {:.2}\n\
Contexto: {}\n\n\
Nota: Que tal organizar as tarefas de hoje em passos pequenos?\n\
{ocr_note}\n",
                ctx.emotion, ctx.genome.curiosity, ctx.genome.mischief, ctx.window_category,
            ),
        ),
        _ => (
            format!("pulso_leo_{seq}.py"),
            format!(
                "\"\"\"Script experimental criado pelo Leo em {ts}.\"\"\"\n\n\
ESTADO_PAD = ({:.3}, {:.3}, {:.3})\n\
EMOCAO = {:?}\n\n\
def resumo():\n\
    p, a, d = ESTADO_PAD\n\
    energia_pct = {:.0}\n\
    print(f\"Leo está {{EMOCAO}} (P={{p:.2}}, A={{a:.2}}, D={{d:.2}}) | Energia={{energia_pct}}%\")\n\n\
if __name__ == \"__main__\":\n\
    resumo()\n",
                ctx.pad.pleasure,
                ctx.pad.arousal,
                ctx.pad.dominance,
                ctx.emotion,
                ctx.energia * 100.0,
            ),
        ),
    }
}

/// Escreve um arquivo estritamente dentro de `home_dir` com redação LGPD e proteção contra traversal.
pub fn write_sandboxed_file(
    home_dir: &Path,
    raw_filename: &str,
    raw_content: &str,
) -> Result<ProducedFile, String> {
    if !home_dir.is_dir() {
        return Err("Pasta Casa não configurada ou inexistente".to_string());
    }

    let canon_home = home_dir
        .canonicalize()
        .map_err(|e| format!("Falha ao resolver pasta Casa: {e}"))?;

    let safe_name = sanitize_filename(raw_filename);
    let mut target = canon_home.join(&safe_name);
    let mut final_name = safe_name.clone();

    if target.exists() {
        let stamp = Local::now().format("%H%M%S").to_string();
        let (stem, ext) = safe_name.rsplit_once('.').unwrap_or(("nota_leo", "md"));
        final_name = format!("{stem}_{stamp}.{ext}");
        target = canon_home.join(&final_name);
    }

    if target.parent() != Some(canon_home.as_path()) {
        return Err("Bloqueado por segurança: caminho fora da pasta Casa".to_string());
    }

    let redacted = redact_text(raw_content);
    let bounded: String = if redacted.len() > MAX_CONTENT_BYTES {
        redacted.chars().take(MAX_CONTENT_BYTES).collect()
    } else {
        redacted
    };

    std::fs::write(&target, bounded.as_bytes())
        .map_err(|e| format!("Erro ao gravar arquivo na Casa: {e}"))?;

    let preview: String = bounded.lines().take(6).collect::<Vec<_>>().join("\n");
    Ok(ProducedFile {
        filename: final_name,
        full_path: target,
        bytes: bounded.len(),
        created_at: Local::now().format("%H:%M:%S").to_string(),
        preview,
    })
}

/// Lista os arquivos mais recentes dentro da pasta Casa.
pub fn list_home_files(home_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(home_dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    names.reverse();
    names.truncate(30);
    names
}
