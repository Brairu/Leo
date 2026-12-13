//! Assistente Seguro no Windows (V2.0):
//! valida ações de resumo de arquivo, organização de pasta e abertura de apps em whitelist,
//! exigindo confirmação explícita na camada Win32 antes de qualquer execução.

use std::path::{Path, PathBuf};

use crate::perception::redact_text;

pub const AUTHORIZED_APPS: &[(&str, &str, &str)] = &[
    ("notepad", "Bloco de Notas", "notepad.exe"),
    ("calc", "Calculadora", "calc.exe"),
    ("explorer", "Explorador de Arquivos", "explorer.exe"),
];

#[derive(Debug, Clone)]
pub enum AssistantProposal {
    SummarizeFile { path: PathBuf },
    OrganizeFolder { dir: PathBuf },
    OpenApp { app_id: String },
}

fn is_forbidden_system_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    lower.contains("\\windows")
        || lower.contains("\\program files")
        || lower.contains("\\system32")
        || lower.contains("\\appdata\\local\\temp\\..\\windows")
}

/// Valida a proposta de assistente e retorna descrição legível para o diálogo de confirmação.
pub fn validate_and_describe(proposal: &AssistantProposal) -> Result<String, String> {
    match proposal {
        AssistantProposal::SummarizeFile { path } => {
            if is_forbidden_system_path(path) || !path.is_file() {
                return Err("Arquivo inválido ou em pasta de sistema protegida.".to_string());
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(ext.as_str(), "txt" | "md" | "csv" | "json" | "py" | "log") {
                return Err(format!("Extensão '.{ext}' não autorizada para resumo seguro."));
            }
            Ok(format!(
                "Ler e resumir com redação LGPD o arquivo:\n{}",
                path.display()
            ))
        }
        AssistantProposal::OrganizeFolder { dir } => {
            if is_forbidden_system_path(dir) || !dir.is_dir() {
                return Err("Pasta inválida ou protegida pelo sistema.".to_string());
            }
            Ok(format!(
                "Organizar arquivos da raiz (sem deletar nada) em subpastas Documentos/Codigo/Dados na pasta:\n{}",
                dir.display()
            ))
        }
        AssistantProposal::OpenApp { app_id } => {
            let entry = AUTHORIZED_APPS
                .iter()
                .find(|(id, _, _)| *id == app_id.as_str())
                .ok_or_else(|| format!("Aplicativo '{app_id}' fora da whitelist segura."))?;
            Ok(format!(
                "Abrir aplicativo autorizado do Windows:\n{} ({})",
                entry.1, entry.2
            ))
        }
    }
}

/// Executa uma proposta já confirmada pelo usuário. Para `OpenApp`, retorna `"EXEC:<exe>"`
/// mantendo este módulo 100% puro e sem chamadas Win32.
pub fn execute_confirmed(proposal: &AssistantProposal) -> Result<String, String> {
    let _desc = validate_and_describe(proposal)?;
    match proposal {
        AssistantProposal::SummarizeFile { path } => {
            let bytes = std::fs::read(path).map_err(|e| format!("Falha ao ler arquivo: {e}"))?;
            let slice = &bytes[..bytes.len().min(128 * 1024)];
            let raw = String::from_utf8_lossy(slice);
            let safe = redact_text(&raw);
            let lines = safe.lines().count();
            let words = safe.split_whitespace().count();
            let preview: String = safe.lines().take(3).collect::<Vec<_>>().join(" | ");
            Ok(format!(
                "Resumo seguro ({lines} linhas, {words} palavras): {}",
                preview.chars().take(160).collect::<String>()
            ))
        }
        AssistantProposal::OrganizeFolder { dir } => {
            let entries =
                std::fs::read_dir(dir).map_err(|e| format!("Erro ao listar pasta: {e}"))?;
            let mut moved = 0usize;
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .unwrap_or_default();
                let bucket = match ext.as_str() {
                    "txt" | "md" | "pdf" | "docx" => "Documentos",
                    "py" | "rs" | "js" | "ts" => "Codigo",
                    "csv" | "json" | "log" => "Dados",
                    "png" | "jpg" | "jpeg" => "Imagens",
                    _ => continue,
                };
                let dest_dir = dir.join(bucket);
                std::fs::create_dir_all(&dest_dir)
                    .map_err(|e| format!("Erro ao criar subpasta {bucket}: {e}"))?;
                if let Some(fname) = p.file_name() {
                    let dest = dest_dir.join(fname);
                    if !dest.exists() {
                        std::fs::rename(&p, &dest)
                            .map_err(|e| format!("Erro ao mover arquivo: {e}"))?;
                        moved += 1;
                    }
                }
            }
            Ok(format!("Organização concluída: {moved} arquivo(s) movido(s)."))
        }
        AssistantProposal::OpenApp { app_id } => {
            let entry = AUTHORIZED_APPS
                .iter()
                .find(|(id, _, _)| *id == app_id.as_str())
                .ok_or_else(|| "Aplicativo não autorizado".to_string())?;
            Ok(format!("EXEC:{}", entry.2))
        }
    }
}
