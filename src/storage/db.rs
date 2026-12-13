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

            CREATE VIRTUAL TABLE IF NOT EXISTS episodic_fts USING fts5(
                mem_id UNINDEXED,
                category,
                summary
            );

            CREATE TABLE IF NOT EXISTS world_edges (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                from_node TEXT NOT NULL,
                action TEXT NOT NULL,
                to_node TEXT NOT NULL,
                weight REAL NOT NULL DEFAULT 1.0,
                last_seen TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(from_node, action, to_node)
            );

            CREATE TABLE IF NOT EXISTS sleep_consolidations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                consolidated_at TEXT NOT NULL,
                source_count INTEGER NOT NULL,
                summary TEXT NOT NULL
            );

            INSERT OR IGNORE INTO genome (id, generation, curiosity, mischief, empathy, resilience)
            VALUES (1, 0, 0.5, 0.5, 0.5, 0.5);
            ",
        )?;
        // Backfill de episodic_fts se o banco já existia antes da tabela FTS5
        self.conn.execute(
            "INSERT INTO episodic_fts (mem_id, category, summary)
             SELECT id, category, summary FROM episodic
             WHERE NOT EXISTS (SELECT 1 FROM episodic_fts LIMIT 1)",
            [],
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
        self.conn.execute(
            "INSERT INTO episodic_fts (mem_id, category, summary) VALUES (?1, ?2, ?3)",
            params![id, category, final_summary],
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

    /// Busca híbrida via FTS5 (BM25) com fallback para `LIKE` caso não haja tokens válidos.
    pub fn search_memories_hybrid(&self, query: &str, limit: usize) -> Result<Vec<MemoryRecord>> {
        let safe_limit = limit.clamp(1, 50) as i64;
        let tokens: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 2)
            .take(6)
            .map(|w| format!("\"{}\"", w.to_lowercase()))
            .collect();

        if tokens.is_empty() {
            return self.list_memories(limit, Some(query));
        }

        let match_expr = tokens.join(" OR ");
        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.timestamp, e.category, e.summary
             FROM episodic_fts f
             JOIN episodic e ON e.id = f.mem_id
             WHERE episodic_fts MATCH ?1
             ORDER BY bm25(episodic_fts), e.timestamp DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![match_expr, safe_limit], |row| {
            Ok(MemoryRecord {
                id: row.get(0)?,
                timestamp: row.get(1)?,
                category: row.get(2)?,
                summary: redact_text(&row.get::<_, String>(3)?),
            })
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        if out.is_empty() {
            return self.list_memories(limit, Some(query));
        }
        Ok(out)
    }

    /// Verifica a polaridade PolarMem (`+1` HAS / `-1` NOT_HAS) para um triplo.
    pub fn check_fact_polarity(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
    ) -> Result<Option<i8>> {
        let mut stmt = self.conn.prepare(
            "SELECT polarity FROM facts
             WHERE lower(subject) = lower(?1)
               AND lower(predicate) = lower(?2)
               AND lower(object) = lower(?3)
             ORDER BY polarity ASC LIMIT 1",
        )?;
        let mut rows = stmt.query(params![subject, predicate, object])?;
        if let Some(row) = rows.next()? {
            let pol: i64 = row.get(0)?;
            Ok(Some(if pol < 0 { -1 } else { 1 }))
        } else {
            Ok(None)
        }
    }

    /// Lista fatos aplicando prioridade lexicográfica PolarMem: `NOT_HAS` (`polarity < 0`) bloqueia afirmações conflitantes.
    pub fn list_consistent_facts(&self, limit: usize) -> Result<Vec<FactTriple>> {
        let all = self.list_facts(limit.saturating_mul(2).max(10))?;
        let mut neg_keys: Vec<(String, String, String)> = Vec::new();
        for f in &all {
            if f.polarity < 0 {
                neg_keys.push((
                    f.subject.to_lowercase(),
                    f.predicate.to_lowercase(),
                    f.object.to_lowercase(),
                ));
            }
        }
        let mut filtered = Vec::new();
        for f in all {
            let key = (
                f.subject.to_lowercase(),
                f.predicate.to_lowercase(),
                f.object.to_lowercase(),
            );
            if f.polarity > 0 && neg_keys.contains(&key) {
                continue;
            }
            filtered.push(f);
            if filtered.len() >= limit {
                break;
            }
        }
        // Negativos primeiro (precedência lógica)
        filtered.sort_by_key(|f| if f.polarity < 0 { 0 } else { 1 });
        Ok(filtered)
    }

    /// Registra transição no Grafo de Mundo (`from_node --action--> to_node`).
    pub fn record_world_transition(&self, from_node: &str, action: &str, to_node: &str) -> Result<()> {
        let f_safe = redact_text(from_node);
        let a_safe = redact_text(action);
        let t_safe = redact_text(to_node);
        self.conn.execute(
            "INSERT INTO world_edges (from_node, action, to_node, weight, last_seen)
             VALUES (?1, ?2, ?3, 1.0, datetime('now'))
             ON CONFLICT(from_node, action, to_node) DO UPDATE SET
               weight = MIN(world_edges.weight + 0.5, 20.0),
               last_seen = datetime('now')",
            params![f_safe, a_safe, t_safe],
        )?;
        Ok(())
    }

    /// Consulta transições prováveis a partir de `from_node` ordenadas por peso decrescente.
    pub fn query_world_transitions(
        &self,
        from_node: &str,
        limit: usize,
    ) -> Result<Vec<(String, String, f32)>> {
        let safe_limit = limit.clamp(1, 30) as i64;
        let mut stmt = self.conn.prepare(
            "SELECT action, to_node, weight FROM world_edges
             WHERE from_node = ?1
             ORDER BY weight DESC, last_seen DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![from_node, safe_limit], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, f64>(2)? as f32,
            ))
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item?);
        }
        Ok(out)
    }

    /// Detecta se existe ciclo alcançável a partir de `start_node` no Grafo de Mundo.
    pub fn has_cycle_from(&self, start_node: &str, max_depth: usize) -> Result<bool> {
        let mut stack = vec![(start_node.to_string(), 0usize)];
        let mut visited: Vec<String> = Vec::new();
        while let Some((node, depth)) = stack.pop() {
            if depth >= max_depth {
                continue;
            }
            for (_, next_node, _) in self.query_world_transitions(&node, 10)? {
                if next_node == start_node {
                    return Ok(true);
                }
                if !visited.contains(&next_node) {
                    visited.push(next_node.clone());
                    stack.push((next_node, depth + 1));
                }
            }
        }
        Ok(false)
    }

    /// Consolida episódios recentes em um resumo de longo prazo durante o ciclo de sono.
    pub fn consolidate_sleep(&self) -> Result<Option<String>> {
        let recent = self.list_memories(25, None)?;
        let non_consolidated: Vec<&MemoryRecord> = recent
            .iter()
            .filter(|m| m.category != "consolidated")
            .collect();
        if non_consolidated.is_empty() {
            return Ok(None);
        }
        let sample: Vec<&str> = non_consolidated
            .iter()
            .take(3)
            .map(|m| m.summary.as_str())
            .collect();
        let summary = redact_text(&format!(
            "Consolidação de sono ({} episódios): {}",
            non_consolidated.len(),
            sample.join(" | ")
        ));
        let now = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        self.conn.execute(
            "INSERT INTO sleep_consolidations (consolidated_at, source_count, summary)
             VALUES (?1, ?2, ?3)",
            params![now, non_consolidated.len() as i64, summary],
        )?;
        self.add_memory(
            "consolidated",
            &summary,
            PadState {
                pleasure: 0.6,
                arousal: 0.3,
                dominance: 0.5,
                label: crate::brain::Emotion::Calmo,
            },
        )?;
        Ok(Some(summary))
    }

    /// Remove registros episódicos antigos além de `keep_last` (preservando `consolidated`).
    pub fn purge_old_records(&self, keep_last: usize) -> Result<usize> {
        let deleted = self.conn.execute(
            "DELETE FROM episodic
             WHERE category != 'consolidated'
               AND id NOT IN (
                   SELECT id FROM episodic ORDER BY timestamp DESC, rowid DESC LIMIT ?1
               )",
            params![keep_last.max(1) as i64],
        )?;
        if deleted > 0 {
            self.conn.execute(
                "DELETE FROM episodic_fts WHERE mem_id NOT IN (SELECT id FROM episodic)",
                [],
            )?;
        }
        Ok(deleted)
    }
}
