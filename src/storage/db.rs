//! Persistência local em SQLite embarcado (`rusqlite` + WAL).

use std::path::{Path, PathBuf};

use chrono::Utc;
use rusqlite::{params, Connection, Result};

use crate::brain::facts::FactTriple;
use crate::brain::genome::PersonalityGenome;
use crate::brain::pad::PadState;
use crate::perception::privacy::redact_text;

#[derive(Debug, Clone)]
pub struct MemoryRecord {
    pub id: String,
    pub timestamp: String,
    pub category: String,
    pub summary: String,
}

pub struct MemoryDb {
    conn: Connection,
}

impl MemoryDb {
    /// Abre banco padrão em `LEO_DATA_DIR` (se definido) ou `%LOCALAPPDATA%\LeoOrganism\leo-rs\leo.db`.
    pub fn open_default() -> Result<Self> {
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
        Self::open_path(&dir.join("leo.db"))
    }

    pub fn open_path(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).ok();
            }
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS genome (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                generation INTEGER NOT NULL DEFAULT 0,
                curiosity REAL NOT NULL DEFAULT 0.5,
                mischief REAL NOT NULL DEFAULT 0.5,
                empathy REAL NOT NULL DEFAULT 0.5,
                resilience REAL NOT NULL DEFAULT 0.5,
                mutated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS episodic (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                category TEXT NOT NULL,
                summary TEXT NOT NULL,
                pad_pleasure REAL NOT NULL,
                pad_arousal REAL NOT NULL,
                pad_dominance REAL NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_episodic_ts ON episodic (timestamp DESC);

            CREATE TABLE IF NOT EXISTS snn_weights (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                version INTEGER NOT NULL DEFAULT 1,
                weights_blob BLOB NOT NULL,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS facts (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                subject TEXT NOT NULL,
                predicate TEXT NOT NULL,
                object TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 0.85,
                polarity INTEGER NOT NULL DEFAULT 1,
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(subject, predicate, object)
            );

            CREATE TABLE IF NOT EXISTS preferences (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            INSERT OR IGNORE INTO genome (id, generation, curiosity, mischief, empathy, resilience)
            VALUES (1, 0, 0.5, 0.5, 0.5, 0.5);
            ",
        )?;
        Ok(())
    }

    pub fn load_genome(&self) -> Result<PersonalityGenome> {
        self.conn.query_row(
            "SELECT generation, curiosity, mischief, empathy, resilience FROM genome WHERE id = 1",
            [],
            |row| {
                Ok(PersonalityGenome::new(
                    row.get::<_, f64>(1)? as f32,
                    row.get::<_, f64>(2)? as f32,
                    row.get::<_, f64>(3)? as f32,
                    row.get::<_, f64>(4)? as f32,
                    row.get::<_, i64>(0)?.max(0) as u64,
                ))
            },
        )
    }

    pub fn save_genome(&self, genome: &PersonalityGenome) -> Result<()> {
        self.conn.execute(
            "UPDATE genome SET generation = ?1, curiosity = ?2, mischief = ?3, empathy = ?4, resilience = ?5, mutated_at = datetime('now') WHERE id = 1",
            params![
                genome.generation as i64,
                genome.curiosity as f64,
                genome.mischief as f64,
                genome.empathy as f64,
                genome.resilience as f64,
            ],
        )?;
        Ok(())
    }

    /// Grava memória episódica aplicando `redact_text` antes da inserção.
    pub fn add_memory(&self, category: &str, summary: &str, pad: PadState) -> Result<MemoryRecord> {
        let safe_summary = redact_text(summary);
        let final_summary = if safe_summary.trim().is_empty() {
            "Registro sem conteúdo visível".to_string()
        } else {
            safe_summary
        };
        let ts = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let id = format!("mem_{}", Utc::now().timestamp_nanos_opt().unwrap_or(0));

        self.conn.execute(
            "INSERT INTO episodic (id, timestamp, category, summary, pad_pleasure, pad_arousal, pad_dominance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                ts,
                category,
                final_summary,
                pad.pleasure as f64,
                pad.arousal as f64,
                pad.dominance as f64,
            ],
        )?;

        Ok(MemoryRecord {
            id,
            timestamp: ts,
            category: category.to_string(),
            summary: final_summary,
        })
    }

    pub fn list_memories(&self, limit: usize, query: Option<&str>) -> Result<Vec<MemoryRecord>> {
        let safe_limit = limit.clamp(1, 50) as i64;
        let mut results = Vec::new();
        if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
            let pattern = format!("%{q}%");
            let mut stmt = self.conn.prepare(
                "SELECT id, timestamp, category, summary FROM episodic
                 WHERE summary LIKE ?1
                 ORDER BY timestamp DESC, rowid DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![pattern, safe_limit], |row| {
                Ok(MemoryRecord {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    category: row.get(2)?,
                    summary: redact_text(&row.get::<_, String>(3)?),
                })
            })?;
            for item in rows {
                results.push(item?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, timestamp, category, summary FROM episodic
                 ORDER BY timestamp DESC, rowid DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![safe_limit], |row| {
                Ok(MemoryRecord {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    category: row.get(2)?,
                    summary: redact_text(&row.get::<_, String>(3)?),
                })
            })?;
            for item in rows {
                results.push(item?);
            }
        }
        Ok(results)
    }

    /// Lê valor de configuração na tabela `meta`.
    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM meta WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get::<_, String>(0)?))
        } else {
            Ok(None)
        }
    }

    /// Persiste valor de configuração na tabela `meta`.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            params![key, value],
        )?;
        Ok(())
    }

    /// Salva o BLOB binário dos pesos sinápticos da SNN.
    pub fn save_snn_weights(&self, blob: &[u8]) -> Result<()> {
        self.conn.execute(
            "INSERT INTO snn_weights (id, version, weights_blob, updated_at)
             VALUES (1, 1, ?1, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET version = 1, weights_blob = excluded.weights_blob, updated_at = datetime('now')",
            params![blob],
        )?;
        Ok(())
    }

    /// Carrega o BLOB binário dos pesos sinápticos da SNN, se existir.
    pub fn load_snn_weights(&self) -> Result<Option<Vec<u8>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT weights_blob FROM snn_weights WHERE id = 1")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get::<_, Vec<u8>>(0)?))
        } else {
            Ok(None)
        }
    }

    /// Insere ou atualiza um fato semântico no grafo de conhecimento (aplicando `redact_text`).
    pub fn upsert_fact(&self, fact: &FactTriple) -> Result<()> {
        let subj = redact_text(&fact.subject);
        let pred = redact_text(&fact.predicate);
        let obj = redact_text(&fact.object);
        let pol = if fact.polarity < 0 { -1 } else { 1 };
        self.conn.execute(
            "INSERT INTO facts (subject, predicate, object, confidence, polarity, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))
             ON CONFLICT(subject, predicate, object) DO UPDATE SET
               confidence = excluded.confidence,
               polarity = excluded.polarity,
               updated_at = datetime('now')",
            params![subj, pred, obj, fact.confidence as f64, pol],
        )?;
        Ok(())
    }

    /// Lista fatos semânticos armazenados por ordem de atualização recente.
    pub fn list_facts(&self, limit: usize) -> Result<Vec<FactTriple>> {
        let safe_limit = limit.clamp(1, 50) as i64;
        let mut stmt = self.conn.prepare(
            "SELECT subject, predicate, object, confidence, polarity FROM facts
             ORDER BY updated_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![safe_limit], |row| {
            let pol_raw: i64 = row.get(4)?;
            Ok(FactTriple {
                subject: row.get(0)?,
                predicate: row.get(1)?,
                object: redact_text(&row.get::<_, String>(2)?),
                confidence: row.get::<_, f64>(3)? as f32,
                polarity: if pol_raw < 0 { -1 } else { 1 },
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    /// Salva preferência persistente do usuário/organismo.
    pub fn set_preference(&self, key: &str, value: &str) -> Result<()> {
        let safe_val = redact_text(value);
        self.conn.execute(
            "INSERT INTO preferences (key, value, updated_at) VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = datetime('now')",
            params![key, safe_val],
        )?;
        Ok(())
    }

    /// Lê preferência persistente.
    pub fn get_preference(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM preferences WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get::<_, String>(0)?))
        } else {
            Ok(None)
        }
    }
}
