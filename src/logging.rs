//! Sistema de logs estruturados em memória (ring buffer) + arquivo `leo.log`
//! com redação automática de dados sensíveis (`redact_text`).

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::Local;

use crate::perception::redact_text;

const MAX_LOG_ENTRIES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogCategory {
    Ia,
    Visao,
    Snn,
    Casa,
    Sistema,
}

impl LogCategory {
    pub fn as_tag(self) -> &'static str {
        match self {
            LogCategory::Ia => "IA",
            LogCategory::Visao => "VISAO",
            LogCategory::Snn => "SNN",
            LogCategory::Casa => "CASA",
            LogCategory::Sistema => "SISTEMA",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub category: LogCategory,
    pub message: String,
}

impl LogEntry {
    pub fn format_line(&self) -> String {
        format!("[{}] [{}] {}", self.timestamp, self.category.as_tag(), self.message)
    }
}

#[derive(Debug)]
struct LoggerInner {
    entries: VecDeque<LogEntry>,
    log_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct AppLogger {
    inner: Arc<Mutex<LoggerInner>>,
}

impl Default for AppLogger {
    fn default() -> Self {
        Self::new_default()
    }
}

impl AppLogger {
    /// Cria logger gravando também em `LEO_DATA_DIR\leo.log` (se definido) ou `%LOCALAPPDATA%\LeoOrganism\leo-rs\leo.log`.
    pub fn new_default() -> Self {
        let dir = match std::env::var_os("LEO_DATA_DIR").filter(|s| !s.is_empty()) {
            Some(custom) => PathBuf::from(custom),
            None => {
                let base = std::env::var_os("LOCALAPPDATA")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                base.join("LeoOrganism").join("leo-rs")
            }
        };
        std::fs::create_dir_all(&dir).ok();
        Self::with_path(Some(dir.join("leo.log")))
    }

    /// Cria logger em memória ou com caminho customizado (útil em testes).
    pub fn with_path(log_path: Option<PathBuf>) -> Self {
        if let Some(ref p) = log_path {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).ok();
            }
        }
        Self {
            inner: Arc::new(Mutex::new(LoggerInner {
                entries: VecDeque::with_capacity(MAX_LOG_ENTRIES),
                log_path,
            })),
        }
    }

    pub fn log_file_path(&self) -> Option<PathBuf> {
        self.inner.lock().ok().and_then(|g| g.log_path.clone())
    }

    pub fn log(&self, category: LogCategory, message: impl AsRef<str>) {
        let sanitized = redact_text(message.as_ref());
        let ts = Local::now().format("%H:%M:%S").to_string();
        let entry = LogEntry {
            timestamp: ts,
            category,
            message: sanitized,
        };
        let line = entry.format_line();

        if let Ok(mut guard) = self.inner.lock() {
            if guard.entries.len() >= MAX_LOG_ENTRIES {
                guard.entries.pop_front();
            }
            guard.entries.push_back(entry);

            if let Some(ref path) = guard.log_path {
                if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{line}");
                }
            }
        }
    }

    pub fn entries(&self, filter: Option<LogCategory>) -> Vec<LogEntry> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        guard
            .entries
            .iter()
            .filter(|e| filter.is_none_or(|f| e.category == f))
            .cloned()
            .collect()
    }

    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.entries.clear();
        }
    }
}
