// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Verified Experience Engine (VEX) storage.
//!
//! A local SQLite store of task outcomes that are explicitly verified by an
//! independent verifier (for example a test command, validator, or human
//! review). Only `verified_success` records are eligible for reuse, and
//! self-claims by a model (`verifier` = self/model/llm/none) are rejected so
//! unverified output cannot masquerade as experience.
//!
//! Every row is linked into a SHA-256 hash chain over the fields that matter
//! for retrieval, so silent edits to the database are detectable with
//! `vex verify`. This is tamper-evident storage, not access control: anyone
//! who can write the database can rewrite the whole chain.
#![allow(dead_code)]

use super::*;
use rusqlite::{params, params_from_iter, types::Value as SqlValue, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

pub const OUTCOMES: [&str; 3] = ["verified_success", "failed", "unverified"];
pub const LIFECYCLE_STATUSES: [&str; 4] = ["active", "expired", "quarantined", "superseded"];
pub const VEX_BUSY_TIMEOUT_MS: i64 = 5000;
const MAX_TASK_CHARS: usize = 8192;
const MAX_FIELD_CHARS: usize = 4096;
const SELF_CLAIM_VERIFIERS: [&str; 14] = [
    "self",
    "model",
    "llm",
    "none",
    "unverified",
    "assistant",
    "agent",
    "ai",
    "gpt",
    "claude",
    "gemini",
    "self-claim",
    "self_claim",
    "selfclaim",
];
const STOPWORDS: [&str; 23] = [
    "the", "and", "for", "with", "that", "this", "from", "into", "your", "you", "are", "was",
    "were", "have", "has", "not", "but", "all", "can", "will", "use", "using", "please",
];

#[derive(Clone, Debug, Default)]
pub struct NewExperience {
    pub task: String,
    pub model: String,
    pub strategy: String,
    pub outcome: String,
    pub verifier: String,
    pub evidence: String,
    pub tokens: Option<u64>,
    pub latency_ms: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ExperienceProvenance {
    pub project_id: Option<String>,
    pub supersedes_id: Option<i64>,
    pub source_uri: Option<String>,
    pub session_id: Option<String>,
    pub actor: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct VexFilter {
    pub outcome: Option<String>,
    pub model: Option<String>,
    pub project_id: Option<String>,
    pub status: Option<String>,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct ExperienceRecord {
    pub id: i64,
    pub created_at_unix: u64,
    pub task: String,
    pub task_hash: String,
    pub model: String,
    pub strategy: String,
    pub outcome: String,
    pub verifier: String,
    pub evidence: String,
    pub tokens: Option<u64>,
    pub latency_ms: Option<u64>,
    pub prev_hash: String,
    pub entry_hash: String,
    /// Lifecycle state: `active`, `expired`, `quarantined`, or `superseded`.
    /// Metadata only; not part of the hash chain (so lifecycle changes never forge content).
    pub status: String,
    pub status_reason: String,
    pub project_id: String,
    pub supersedes_id: Option<i64>,
    pub revision: u64,
    pub source_uri: String,
    pub session_id: String,
    pub actor: String,
}

impl ExperienceRecord {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "created_at_unix": self.created_at_unix,
            "task": self.task,
            "task_hash": self.task_hash,
            "model": self.model,
            "strategy": self.strategy,
            "outcome": self.outcome,
            "verifier": self.verifier,
            "evidence": self.evidence,
            "tokens": self.tokens,
            "latency_ms": self.latency_ms,
            "prev_hash": self.prev_hash,
            "entry_hash": self.entry_hash,
            "status": self.status,
            "status_reason": self.status_reason,
            "project_id": if self.project_id.is_empty() { Value::Null } else { json!(self.project_id) },
            "supersedes_id": self.supersedes_id,
            "revision": self.revision,
            "provenance": {
                "source": "vex",
                "record_id": self.id,
                "entry_hash": self.entry_hash,
                "created_at_unix": self.created_at_unix,
                "model": self.model,
                "strategy": self.strategy,
                "verifier": self.verifier,
                "project_id": if self.project_id.is_empty() { Value::Null } else { json!(self.project_id) },
                "supersedes_id": self.supersedes_id,
                "revision": self.revision,
                "source_uri": if self.source_uri.is_empty() { Value::Null } else { json!(self.source_uri) },
                "session_id": if self.session_id.is_empty() { Value::Null } else { json!(self.session_id) },
                "actor": if self.actor.is_empty() { Value::Null } else { json!(self.actor) },
            },
        })
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn task_hash(task: &str) -> String {
    sha256_hex(task.trim())
}

fn entry_hash(
    prev_hash: &str,
    created_at_unix: u64,
    task_hash: &str,
    fields: &NewExperience,
) -> String {
    let payload = json!({
        "prev_hash": prev_hash,
        "created_at_unix": created_at_unix,
        "task_hash": task_hash,
        "model": fields.model,
        "strategy": fields.strategy,
        "outcome": fields.outcome,
        "verifier": fields.verifier,
        "evidence": fields.evidence,
        "tokens": fields.tokens,
        "latency_ms": fields.latency_ms,
    });
    sha256_hex(&payload.to_string())
}

// Hash inputs mirror the VEX provenance column set.
#[allow(clippy::too_many_arguments)]
fn entry_hash_with_provenance(
    prev_hash: &str,
    created_at_unix: u64,
    task_hash: &str,
    fields: &NewExperience,
    project_id: &str,
    supersedes_id: Option<i64>,
    revision: u64,
    source_uri: &str,
    session_id: &str,
    actor: &str,
) -> String {
    if project_id.is_empty()
        && supersedes_id.is_none()
        && revision <= 1
        && source_uri.is_empty()
        && session_id.is_empty()
        && actor.is_empty()
    {
        return entry_hash(prev_hash, created_at_unix, task_hash, fields);
    }
    let mut payload = json!({
        "prev_hash": prev_hash,
        "created_at_unix": created_at_unix,
        "task_hash": task_hash,
        "model": fields.model,
        "strategy": fields.strategy,
        "outcome": fields.outcome,
        "verifier": fields.verifier,
        "evidence": fields.evidence,
        "tokens": fields.tokens,
        "latency_ms": fields.latency_ms,
    });
    if let Some(obj) = payload.as_object_mut() {
        if !project_id.is_empty() {
            obj.insert("project_id".into(), json!(project_id));
        }
        if let Some(sid) = supersedes_id {
            obj.insert("supersedes_id".into(), json!(sid));
        }
        if revision > 1 {
            obj.insert("revision".into(), json!(revision));
        }
        if !source_uri.is_empty() {
            obj.insert("source_uri".into(), json!(source_uri));
        }
        if !session_id.is_empty() {
            obj.insert("session_id".into(), json!(session_id));
        }
        if !actor.is_empty() {
            obj.insert("actor".into(), json!(actor));
        }
    }
    sha256_hex(&payload.to_string())
}

fn ensure_column(
    conn: &Connection,
    col_name: &str,
    alter_sql: &str,
) -> std::result::Result<(), String> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('experiences') WHERE name = ?1",
            params![col_name],
            |r| r.get(0),
        )
        .map_err(|e| format!("cannot inspect experience schema ({col_name}): {e}"))?;
    if exists == 0 {
        conn.execute_batch(alter_sql)
            .map_err(|e| format!("cannot migrate experience schema ({col_name}): {e}"))?;
    }
    Ok(())
}

pub fn open(path: &Path) -> std::result::Result<Connection, String> {
    init_sqlite_vec_extension();
    if path.as_os_str().is_empty() {
        return Err("database path must not be empty".into());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("cannot create database directory {}: {e}", parent.display())
            })?;
        }
    }
    let conn =
        Connection::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    conn.execute_batch(&format!(
        "PRAGMA busy_timeout = {VEX_BUSY_TIMEOUT_MS};
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;
         PRAGMA mmap_size = 67108864;
         PRAGMA cache_size = -16384;
         PRAGMA foreign_keys = ON;"
    ))
    .map_err(|e| format!("cannot configure SQLite pragmas: {e}"))?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS experiences (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            created_at_unix INTEGER NOT NULL,
            task TEXT NOT NULL,
            task_hash TEXT NOT NULL,
            model TEXT NOT NULL,
            strategy TEXT NOT NULL,
            outcome TEXT NOT NULL CHECK(outcome IN ('verified_success','failed','unverified')),
            verifier TEXT NOT NULL,
            evidence TEXT NOT NULL,
            tokens INTEGER,
            latency_ms INTEGER,
            prev_hash TEXT NOT NULL,
            entry_hash TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'active',
            status_reason TEXT NOT NULL DEFAULT '',
            project_id TEXT NOT NULL DEFAULT '',
            supersedes_id INTEGER,
            revision INTEGER NOT NULL DEFAULT 1,
            source_uri TEXT NOT NULL DEFAULT '',
            session_id TEXT NOT NULL DEFAULT '',
            actor TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_experiences_task_hash ON experiences(task_hash);
        CREATE INDEX IF NOT EXISTS idx_experiences_outcome ON experiences(outcome);
        CREATE TABLE IF NOT EXISTS experience_vectors (
            experience_id INTEGER PRIMARY KEY REFERENCES experiences(id) ON DELETE CASCADE,
            dims INTEGER NOT NULL,
            model TEXT NOT NULL,
            vector_blob BLOB NOT NULL
        );",
    )
    .map_err(|e| format!("cannot initialize experience schema: {e}"))?;

    // Backward-compatible migrations for databases created before lifecycle or provenance columns existed.
    ensure_column(
        &conn,
        "status",
        "ALTER TABLE experiences ADD COLUMN status TEXT NOT NULL DEFAULT 'active';
         ALTER TABLE experiences ADD COLUMN status_reason TEXT NOT NULL DEFAULT '';",
    )?;
    ensure_column(
        &conn,
        "project_id",
        "ALTER TABLE experiences ADD COLUMN project_id TEXT NOT NULL DEFAULT '';",
    )?;
    ensure_column(
        &conn,
        "supersedes_id",
        "ALTER TABLE experiences ADD COLUMN supersedes_id INTEGER;",
    )?;
    ensure_column(
        &conn,
        "revision",
        "ALTER TABLE experiences ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;",
    )?;
    ensure_column(
        &conn,
        "source_uri",
        "ALTER TABLE experiences ADD COLUMN source_uri TEXT NOT NULL DEFAULT '';",
    )?;
    ensure_column(
        &conn,
        "session_id",
        "ALTER TABLE experiences ADD COLUMN session_id TEXT NOT NULL DEFAULT '';",
    )?;
    ensure_column(
        &conn,
        "actor",
        "ALTER TABLE experiences ADD COLUMN actor TEXT NOT NULL DEFAULT '';",
    )?;

    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_experiences_project ON experiences(project_id, outcome, status);
         CREATE INDEX IF NOT EXISTS idx_experiences_model ON experiences(model, outcome);
         CREATE INDEX IF NOT EXISTS idx_experiences_supersedes ON experiences(supersedes_id);",
    )
    .map_err(|e| format!("cannot create VEX indexes: {e}"))?;

    // SQLite FTS5 full-text index synchronized via triggers (CONT-18).
    let fts_existed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'experiences_fts'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS experiences_fts USING fts5(
            task, model, strategy, evidence,
            content='experiences',
            content_rowid='id',
            tokenize='porter unicode61'
        );
        CREATE TRIGGER IF NOT EXISTS experiences_fts_ai AFTER INSERT ON experiences BEGIN
            INSERT INTO experiences_fts(rowid, task, model, strategy, evidence)
            VALUES (new.id, new.task, new.model, new.strategy, new.evidence);
        END;
        CREATE TRIGGER IF NOT EXISTS experiences_fts_ad AFTER DELETE ON experiences BEGIN
            INSERT INTO experiences_fts(experiences_fts, rowid, task, model, strategy, evidence)
            VALUES ('delete', old.id, old.task, old.model, old.strategy, old.evidence);
        END;
        CREATE TRIGGER IF NOT EXISTS experiences_fts_au AFTER UPDATE ON experiences BEGIN
            INSERT INTO experiences_fts(experiences_fts, rowid, task, model, strategy, evidence)
            VALUES ('delete', old.id, old.task, old.model, old.strategy, old.evidence);
            INSERT INTO experiences_fts(rowid, task, model, strategy, evidence)
            VALUES (new.id, new.task, new.model, new.strategy, new.evidence);
        END;",
    )
    .map_err(|e| format!("cannot initialize VEX FTS5 index: {e}"))?;
    if fts_existed == 0 {
        conn.execute(
            "INSERT INTO experiences_fts(experiences_fts) VALUES('rebuild')",
            [],
        )
        .map_err(|e| format!("cannot rebuild VEX FTS5 index: {e}"))?;
    }
    Ok(conn)
}

fn clean_field(name: &str, raw: &str, max_chars: usize) -> std::result::Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > max_chars {
        return Err(format!("{name} exceeds {max_chars} characters"));
    }
    if trimmed.contains('\0') {
        return Err(format!("{name} must not contain NUL bytes"));
    }
    Ok(trimmed.to_string())
}

pub fn add_experience(
    conn: &Connection,
    input: &NewExperience,
) -> std::result::Result<ExperienceRecord, String> {
    add_experience_with_provenance(conn, input, &ExperienceProvenance::default())
}

pub fn add_experience_with_provenance(
    conn: &Connection,
    input: &NewExperience,
    provenance: &ExperienceProvenance,
) -> std::result::Result<ExperienceRecord, String> {
    let task = clean_field("task", &input.task, MAX_TASK_CHARS)?;
    if task.is_empty() {
        return Err("task must not be empty".into());
    }
    let model = clean_field("model", &input.model, 128)?;
    if model.is_empty() {
        return Err("model must not be empty".into());
    }
    let strategy = clean_field("strategy", &input.strategy, 128)?;
    let strategy = if strategy.is_empty() {
        "single_agent".to_string()
    } else {
        strategy
    };
    let outcome = input.outcome.trim().to_ascii_lowercase();
    if !OUTCOMES.contains(&outcome.as_str()) {
        return Err(format!(
            "outcome must be one of {}; got '{}'",
            OUTCOMES.join(", "),
            input.outcome
        ));
    }
    let verifier = clean_field("verifier", &input.verifier, 128)?;
    // Redact common secret shapes before persistence: experience records are
    // long-lived and may be exported or listed. The verifier is checked below
    // against the original (trimmed) value.
    let evidence = clean_field(
        "evidence",
        &crate::shield::redact_sensitive(&input.evidence),
        MAX_FIELD_CHARS,
    )?;
    let task = crate::shield::redact_sensitive(&task);
    if outcome == "verified_success" {
        if verifier.is_empty() {
            return Err("verified_success requires an independent --verifier".into());
        }
        if SELF_CLAIM_VERIFIERS.contains(&verifier.to_ascii_lowercase().as_str()) {
            return Err(format!(
                "verifier '{verifier}' is a self-claim; verified_success requires independent verification"
            ));
        }
        if evidence.is_empty() {
            return Err("verified_success requires non-empty --evidence".into());
        }
    }

    let project_id = clean_field(
        "project_id",
        provenance.project_id.as_deref().unwrap_or(""),
        128,
    )?;
    let source_uri = clean_field(
        "source_uri",
        &crate::shield::redact_sensitive(provenance.source_uri.as_deref().unwrap_or("")),
        512,
    )?;
    let session_id = clean_field(
        "session_id",
        provenance.session_id.as_deref().unwrap_or(""),
        128,
    )?;
    let actor = clean_field("actor", provenance.actor.as_deref().unwrap_or(""), 128)?;

    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("cannot begin insert transaction: {e}"))?;

    let mut revision: u64 = 1;
    if let Some(old_id) = provenance.supersedes_id {
        let old_rev: Option<i64> = tx
            .query_row(
                "SELECT revision FROM experiences WHERE id = ?1",
                params![old_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("cannot look up superseded experience {old_id}: {e}"))?;
        let Some(old_rev) = old_rev else {
            return Err(format!("supersedes_id {old_id} not found"));
        };
        revision = (old_rev.max(1) as u64).saturating_add(1);
    }

    let task_hash_s = task_hash(&task);
    let prev_hash: String = tx
        .query_row(
            "SELECT entry_hash FROM experiences ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("cannot read experience chain head: {e}"))?
        .unwrap_or_else(|| "0".repeat(64));
    let created_at_unix = now_unix();
    let normalized = NewExperience {
        task: task.clone(),
        model: model.clone(),
        strategy: strategy.clone(),
        outcome: outcome.clone(),
        verifier: verifier.clone(),
        evidence: evidence.clone(),
        tokens: input.tokens,
        latency_ms: input.latency_ms,
    };
    let entry_hash_s = entry_hash_with_provenance(
        &prev_hash,
        created_at_unix,
        &task_hash_s,
        &normalized,
        &project_id,
        provenance.supersedes_id,
        revision,
        &source_uri,
        &session_id,
        &actor,
    );
    tx.execute(
        "INSERT INTO experiences
         (created_at_unix, task, task_hash, model, strategy, outcome, verifier, evidence, tokens, latency_ms, prev_hash, entry_hash, project_id, supersedes_id, revision, source_uri, session_id, actor)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            created_at_unix as i64,
            task,
            task_hash_s,
            model,
            strategy,
            outcome,
            verifier,
            evidence,
            input.tokens.map(|t| t as i64),
            input.latency_ms.map(|l| l as i64),
            prev_hash,
            entry_hash_s,
            project_id,
            provenance.supersedes_id,
            revision as i64,
            source_uri,
            session_id,
            actor,
        ],
    )
    .map_err(|e| format!("cannot insert experience: {e}"))?;
    let id = tx.last_insert_rowid();

    if let Some(old_id) = provenance.supersedes_id {
        tx.execute(
            "UPDATE experiences SET status = 'superseded', status_reason = ?1 WHERE id = ?2",
            params![format!("superseded by #{id}"), old_id],
        )
        .map_err(|e| format!("cannot mark experience {old_id} superseded: {e}"))?;
    }

    tx.commit()
        .map_err(|e| format!("cannot commit experience insert: {e}"))?;

    Ok(ExperienceRecord {
        id,
        created_at_unix,
        task,
        task_hash: task_hash_s,
        model,
        strategy,
        outcome,
        verifier,
        evidence,
        tokens: input.tokens,
        latency_ms: input.latency_ms,
        prev_hash,
        entry_hash: entry_hash_s,
        status: "active".into(),
        status_reason: String::new(),
        project_id,
        supersedes_id: provenance.supersedes_id,
        revision,
        source_uri,
        session_id,
        actor,
    })
}

pub fn supersede_experience(
    conn: &Connection,
    old_id: i64,
    input: &NewExperience,
    mut provenance: ExperienceProvenance,
) -> std::result::Result<ExperienceRecord, String> {
    provenance.supersedes_id = Some(old_id);
    add_experience_with_provenance(conn, input, &provenance)
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExperienceRecord> {
    let created: i64 = row.get(1)?;
    let tokens: Option<i64> = row.get(9)?;
    let latency: Option<i64> = row.get(10)?;
    let revision: i64 = row.get(17)?;
    Ok(ExperienceRecord {
        id: row.get(0)?,
        created_at_unix: created.max(0) as u64,
        task: row.get(2)?,
        task_hash: row.get(3)?,
        model: row.get(4)?,
        strategy: row.get(5)?,
        outcome: row.get(6)?,
        verifier: row.get(7)?,
        evidence: row.get(8)?,
        tokens: tokens.map(|t| t.max(0) as u64),
        latency_ms: latency.map(|l| l.max(0) as u64),
        prev_hash: row.get(11)?,
        entry_hash: row.get(12)?,
        status: row.get(13)?,
        status_reason: row.get(14)?,
        project_id: row.get(15)?,
        supersedes_id: row.get(16)?,
        revision: revision.max(1) as u64,
        source_uri: row.get(18)?,
        session_id: row.get(19)?,
        actor: row.get(20)?,
    })
}

const SELECT_COLS: &str = "id, created_at_unix, task, task_hash, model, strategy, outcome, verifier, evidence, tokens, latency_ms, prev_hash, entry_hash, status, status_reason, project_id, supersedes_id, revision, source_uri, session_id, actor";
const SELECT_COLS_E: &str = "e.id, e.created_at_unix, e.task, e.task_hash, e.model, e.strategy, e.outcome, e.verifier, e.evidence, e.tokens, e.latency_ms, e.prev_hash, e.entry_hash, e.status, e.status_reason, e.project_id, e.supersedes_id, e.revision, e.source_uri, e.session_id, e.actor";

fn build_filter_clauses(
    alias: &str,
    filter: &VexFilter,
    clauses: &mut Vec<String>,
    bind_values: &mut Vec<SqlValue>,
) -> std::result::Result<(), String> {
    if let Some(ref outcome) = filter.outcome {
        let norm = outcome.trim().to_ascii_lowercase();
        if !norm.is_empty() && norm != "all" {
            if !OUTCOMES.contains(&norm.as_str()) {
                return Err(format!("unknown outcome filter '{norm}'"));
            }
            clauses.push(format!("{alias}outcome = ?"));
            bind_values.push(SqlValue::Text(norm));
        }
    }
    if let Some(ref model) = filter.model {
        let norm = model.trim();
        if !norm.is_empty() && norm != "all" {
            clauses.push(format!("{alias}model = ?"));
            bind_values.push(SqlValue::Text(norm.to_string()));
        }
    }
    if let Some(ref project_id) = filter.project_id {
        let norm = project_id.trim();
        if !norm.is_empty() && norm != "all" {
            clauses.push(format!("{alias}project_id = ?"));
            bind_values.push(SqlValue::Text(norm.to_string()));
        }
    }
    if let Some(ref status) = filter.status {
        let norm = status.trim().to_ascii_lowercase();
        if !norm.is_empty() && norm != "all" {
            if !LIFECYCLE_STATUSES.contains(&norm.as_str()) {
                return Err(format!("unknown status filter '{norm}'"));
            }
            clauses.push(format!("{alias}status = ?"));
            bind_values.push(SqlValue::Text(norm));
        }
    }
    Ok(())
}

pub fn list_experiences_filtered(
    conn: &Connection,
    filter: &VexFilter,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    let limit = if filter.limit == 0 {
        25
    } else {
        filter.limit.clamp(1, 500)
    } as i64;
    let mut clauses = Vec::new();
    let mut bind_values: Vec<SqlValue> = Vec::new();
    build_filter_clauses("", filter, &mut clauses, &mut bind_values)?;
    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    bind_values.push(SqlValue::Integer(limit));
    let sql = format!("SELECT {SELECT_COLS} FROM experiences {where_sql} ORDER BY id DESC LIMIT ?");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params_from_iter(bind_values.iter()), row_to_record)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn list_experiences(
    conn: &Connection,
    limit: usize,
    outcome_filter: Option<&str>,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    list_experiences_filtered(
        conn,
        &VexFilter {
            outcome: outcome_filter.map(str::to_string),
            limit,
            ..Default::default()
        },
    )
}

/// Sanitize a free-text query into safe quoted FTS5 prefix tokens so special
/// characters (`"`, `*`, `:`, boolean keywords) cannot cause syntax errors.
fn build_fts5_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty() && t.chars().any(char::is_alphanumeric))
        .take(12)
        .map(|t| format!("\"{}\"*", t.replace('"', "")))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

/// Full-text search over VEX experiences using SQLite FTS5 (`bm25` ranked).
pub fn search_experiences(
    conn: &Connection,
    query: &str,
    limit: usize,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    search_experiences_filtered(
        conn,
        query,
        &VexFilter {
            limit,
            ..Default::default()
        },
    )
}

/// Full-text FTS5 (`bm25` ranked) search combined with structured filters.
pub fn search_experiences_filtered(
    conn: &Connection,
    query: &str,
    filter: &VexFilter,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    let limit = if filter.limit == 0 {
        25
    } else {
        filter.limit.clamp(1, 200)
    } as i64;
    let Some(fts_query) = build_fts5_query(query) else {
        return list_experiences_filtered(conn, filter);
    };
    let mut clauses = vec!["experiences_fts MATCH ?".to_string()];
    let mut bind_values: Vec<SqlValue> = vec![SqlValue::Text(fts_query)];
    build_filter_clauses("e.", filter, &mut clauses, &mut bind_values)?;
    bind_values.push(SqlValue::Integer(limit));
    let sql = format!(
        "SELECT {SELECT_COLS_E}
         FROM experiences_fts f
         JOIN experiences e ON e.id = f.rowid
         WHERE {}
         ORDER BY bm25(experiences_fts), e.id DESC
         LIMIT ?",
        clauses.join(" AND ")
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params_from_iter(bind_values.iter()), row_to_record)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

/// Return full revision/supersede lineage for a record in chronological order.
pub fn revision_history(
    conn: &Connection,
    id: i64,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    let mut visited = HashSet::new();
    let mut current_id = id;
    for _ in 0..100 {
        if !visited.insert(current_id) {
            break;
        }
        let parent: Option<i64> = conn
            .query_row(
                "SELECT supersedes_id FROM experiences WHERE id = ?1",
                params![current_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        match parent {
            Some(pid) => current_id = pid,
            None => break,
        }
    }

    let mut chain = Vec::new();
    let mut seen_forward = HashSet::new();
    let mut cursor = Some(current_id);
    for _ in 0..100 {
        let Some(cid) = cursor else { break };
        if !seen_forward.insert(cid) {
            break;
        }
        let rec: Option<ExperienceRecord> = conn
            .query_row(
                &format!("SELECT {SELECT_COLS} FROM experiences WHERE id = ?1"),
                params![cid],
                row_to_record,
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(rec) = rec else {
            break;
        };
        chain.push(rec);
        cursor = conn
            .query_row(
                "SELECT id FROM experiences WHERE supersedes_id = ?1 ORDER BY id ASC LIMIT 1",
                params![cid],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
    }
    if chain.is_empty() {
        return Err(format!("experience id {id} not found"));
    }
    Ok(chain)
}

/// Recompute the full hash chain and report the first inconsistency.
pub fn verify_chain(conn: &Connection) -> std::result::Result<Value, String> {
    let sql = format!("SELECT {SELECT_COLS} FROM experiences ORDER BY id ASC");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_record)
        .map_err(|e| e.to_string())?;
    let mut prev_hash = "0".repeat(64);
    let mut entries = 0u64;
    for row in rows {
        let rec = row.map_err(|e| e.to_string())?;
        let fields = NewExperience {
            task: rec.task.clone(),
            model: rec.model.clone(),
            strategy: rec.strategy.clone(),
            outcome: rec.outcome.clone(),
            verifier: rec.verifier.clone(),
            evidence: rec.evidence.clone(),
            tokens: rec.tokens,
            latency_ms: rec.latency_ms,
        };
        let recomputed = entry_hash_with_provenance(
            &rec.prev_hash,
            rec.created_at_unix,
            &rec.task_hash,
            &fields,
            &rec.project_id,
            rec.supersedes_id,
            rec.revision,
            &rec.source_uri,
            &rec.session_id,
            &rec.actor,
        );
        if rec.prev_hash != prev_hash {
            return Ok(json!({
                "valid": false,
                "entries_checked": entries,
                "first_invalid_id": rec.id,
                "error": "prev_hash does not link to the previous row",
            }));
        }
        if recomputed != rec.entry_hash {
            return Ok(json!({
                "valid": false,
                "entries_checked": entries,
                "first_invalid_id": rec.id,
                "error": "entry_hash mismatch; row content was modified",
            }));
        }
        if task_hash(&rec.task) != rec.task_hash {
            return Ok(json!({
                "valid": false,
                "entries_checked": entries,
                "first_invalid_id": rec.id,
                "error": "task_hash does not match stored task text",
            }));
        }
        prev_hash = rec.entry_hash;
        entries += 1;
    }
    Ok(json!({
        "valid": true,
        "entries": entries,
        "last_hash": if entries == 0 { Value::Null } else { json!(prev_hash) },
    }))
}

/// Verify hash chain integrity and optionally log the verification decision to Shield's audit chain.
pub fn verify_chain_with_audit(
    conn: &Connection,
    audit_log: Option<&Path>,
    actor: &str,
) -> std::result::Result<Value, String> {
    let mut chain = verify_chain(conn)?;
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap_or_else(|_| "unknown".into());
    let busy_timeout_ms: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap_or(0);
    if let Some(obj) = chain.as_object_mut() {
        obj.insert("journal_mode".into(), json!(journal_mode));
        obj.insert("busy_timeout_ms".into(), json!(busy_timeout_ms));
    }
    if let Some(log_path) = audit_log {
        let valid = chain["valid"].as_bool().unwrap_or(false);
        let decision = crate::shield::Decision {
            action: "vex.verify".into(),
            resource: "vex.sqlite".into(),
            effect: if valid {
                crate::shield::Effect::Allow
            } else {
                crate::shield::Effect::Deny
            },
            rule_id: Some("vex-hash-chain".into()),
            reason: if valid {
                format!("VEX chain verified ({} entries)", chain["entries"])
            } else {
                chain["error"]
                    .as_str()
                    .unwrap_or("VEX chain verification failed")
                    .to_string()
            },
            matched_rules: Vec::new(),
            policy_version: 1,
        };
        let entry = crate::shield::append_audit(log_path, actor, &decision)?;
        if let Some(obj) = chain.as_object_mut() {
            obj.insert("audit_logged".into(), json!(true));
            obj.insert("audit_entry".into(), entry.to_json());
        }
    }
    Ok(chain)
}

fn task_tokens(task: &str) -> HashSet<String> {
    task.split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.len() >= 2 && !STOPWORDS.contains(&w.as_str()))
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    inter / union
}

/// Return verified experiences whose task is the same or sufficiently similar
/// (token Jaccard >= 0.5). Failed/unverified/superseded/quarantined records are never recommended.
pub fn recommend(
    conn: &Connection,
    task: &str,
    limit: usize,
) -> std::result::Result<Value, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("task must not be empty".into());
    }
    let limit = limit.clamp(1, 20);
    // A tampered experience store is never trusted for reuse.
    let chain = verify_chain(conn)?;
    if chain["valid"] != true {
        return Ok(json!({
            "task_hash": task_hash(task),
            "verified_only": true,
            "chain_valid": false,
            "reuse_recommended": false,
            "matches": [],
            "warning": "experience store failed hash-chain verification; run `vex verify` and repair/quarantine before reuse",
            "chain": chain,
            "advisory_only": true,
            "policy_authority": "shield",
        }));
    }
    let sql = format!(
        "SELECT {SELECT_COLS} FROM experiences WHERE outcome = 'verified_success' AND status = 'active' ORDER BY id DESC LIMIT 10000"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], row_to_record)
        .map_err(|e| e.to_string())?;
    let query_hash = task_hash(task);
    let query_tokens = task_tokens(task);
    let mut scored: Vec<(f64, bool, ExperienceRecord)> = Vec::new();
    for row in rows {
        let rec = row.map_err(|e| e.to_string())?;
        let exact = rec.task_hash == query_hash;
        let similarity = if exact {
            1.0
        } else {
            jaccard(&query_tokens, &task_tokens(&rec.task))
        };
        if exact || similarity >= 0.5 {
            scored.push((similarity, exact, rec));
        }
    }
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.2.tokens
                    .unwrap_or(u64::MAX)
                    .cmp(&b.2.tokens.unwrap_or(u64::MAX))
            })
            .then_with(|| b.2.id.cmp(&a.2.id))
    });
    let matches: Vec<Value> = scored
        .into_iter()
        .take(limit)
        .map(|(similarity, exact, rec)| {
            json!({
                "id": rec.id,
                "similarity": (similarity * 1000.0).round() / 1000.0,
                "exact_task_match": exact,
                "model": rec.model,
                "strategy": rec.strategy,
                "verifier": rec.verifier,
                "evidence": rec.evidence,
                "tokens": rec.tokens,
                "latency_ms": rec.latency_ms,
                "created_at_unix": rec.created_at_unix,
                "project_id": if rec.project_id.is_empty() { Value::Null } else { json!(rec.project_id) },
                "supersedes_id": rec.supersedes_id,
                "revision": rec.revision,
                "provenance": {
                    "source": "vex",
                    "record_id": rec.id,
                    "entry_hash": rec.entry_hash,
                    "strategy": rec.strategy,
                    "model": rec.model,
                    "verifier": rec.verifier,
                    "created_at_unix": rec.created_at_unix,
                    "revision": rec.revision,
                    "supersedes_id": rec.supersedes_id,
                },
            })
        })
        .collect();
    Ok(json!({
        "task_hash": query_hash,
        "verified_only": true,
        "chain_valid": true,
        "reuse_recommended": !matches.is_empty(),
        "matches": matches,
        "advisory_only": true,
        "policy_authority": "shield",
        "caveat": "Advisory only: replayed experience never overrides Shield policy and must be re-verified against the current repository and environment.",
    }))
}

/// Quarantine a record so it is no longer eligible for reuse. Keeps the row
/// and its evidence for investigation; content hash chain is unchanged.
pub fn quarantine_experience(
    conn: &Connection,
    id: i64,
    reason: &str,
) -> std::result::Result<Value, String> {
    let reason = clean_field("reason", reason, 512)?;
    let changed = conn
        .execute(
            "UPDATE experiences SET status = 'quarantined', status_reason = ?1 WHERE id = ?2",
            params![reason, id],
        )
        .map_err(|e| format!("cannot quarantine experience: {e}"))?;
    if changed == 0 {
        return Err(format!("experience id {id} not found"));
    }
    Ok(json!({"id": id, "status": "quarantined", "reason": reason, "reusable": false}))
}

/// Delete a record and rebuild the hash chain over the remaining rows so the
/// store still verifies. Returns what was removed (bounded, redacted).
pub fn delete_experience(conn: &Connection, id: i64) -> std::result::Result<Value, String> {
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("cannot begin delete transaction: {e}"))?;
    let removed: Option<ExperienceRecord> = tx
        .query_row(
            &format!("SELECT {SELECT_COLS} FROM experiences WHERE id = ?1"),
            params![id],
            row_to_record,
        )
        .optional()
        .map_err(|e| format!("cannot read experience: {e}"))?;
    let Some(removed) = removed else {
        return Err(format!("experience id {id} not found"));
    };
    tx.execute("DELETE FROM experiences WHERE id = ?1", params![id])
        .map_err(|e| format!("cannot delete experience: {e}"))?;
    let remaining: Vec<ExperienceRecord> = {
        let sql = format!("SELECT {SELECT_COLS} FROM experiences ORDER BY id ASC");
        let mut stmt = tx.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], row_to_record)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        out
    };
    let mut prev = "0".repeat(64);
    let mut rehashed = 0u64;
    for rec in &remaining {
        let fields = NewExperience {
            task: rec.task.clone(),
            model: rec.model.clone(),
            strategy: rec.strategy.clone(),
            outcome: rec.outcome.clone(),
            verifier: rec.verifier.clone(),
            evidence: rec.evidence.clone(),
            tokens: rec.tokens,
            latency_ms: rec.latency_ms,
        };
        let new_hash = entry_hash_with_provenance(
            &prev,
            rec.created_at_unix,
            &rec.task_hash,
            &fields,
            &rec.project_id,
            rec.supersedes_id,
            rec.revision,
            &rec.source_uri,
            &rec.session_id,
            &rec.actor,
        );
        tx.execute(
            "UPDATE experiences SET prev_hash = ?1, entry_hash = ?2 WHERE id = ?3",
            params![prev, new_hash, rec.id],
        )
        .map_err(|e| format!("cannot rehash experience chain: {e}"))?;
        prev = new_hash;
        rehashed += 1;
    }
    tx.commit()
        .map_err(|e| format!("cannot commit delete transaction: {e}"))?;
    Ok(json!({
        "deleted_id": id,
        "deleted_outcome": removed.outcome,
        "deleted_task_hash": removed.task_hash,
        "rehashed_remaining": rehashed,
        "note": "remaining rows were re-chained; any previously exported chain head no longer matches",
    }))
}

/// Mark old records as `expired`. With `keep_verified = true`, verified
/// successes stay active. Expired rows keep their content hash and are no
/// longer reusable.
pub fn expire_experiences(
    conn: &Connection,
    older_than_secs: u64,
    keep_verified: bool,
) -> std::result::Result<Value, String> {
    let cutoff = now_unix().saturating_sub(older_than_secs) as i64;
    let changed = if keep_verified {
        conn.execute(
            "UPDATE experiences SET status = 'expired', status_reason = 'age-policy' WHERE created_at_unix < ?1 AND status = 'active' AND outcome != 'verified_success'",
            params![cutoff],
        )
    } else {
        conn.execute(
            "UPDATE experiences SET status = 'expired', status_reason = 'age-policy' WHERE created_at_unix < ?1 AND status = 'active'",
            params![cutoff],
        )
    }
    .map_err(|e| format!("cannot expire experiences: {e}"))?;
    Ok(json!({
        "expired": changed,
        "older_than_secs": older_than_secs,
        "keep_verified": keep_verified,
        "cutoff_unix": cutoff,
    }))
}

pub fn stats(conn: &Connection) -> std::result::Result<Value, String> {
    let mut counts: HashMap<String, u64> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT outcome, COUNT(*) FROM experiences GROUP BY outcome")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for r in rows {
            let (outcome, count) = r.map_err(|e| e.to_string())?;
            counts.insert(outcome, count.max(0) as u64);
        }
    }
    let mut status_counts: HashMap<String, u64> = HashMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT status, COUNT(*) FROM experiences GROUP BY status")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for r in rows {
            let (status, count) = r.map_err(|e| e.to_string())?;
            status_counts.insert(status, count.max(0) as u64);
        }
    }
    let project_count: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT project_id) FROM experiences WHERE project_id != ''",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode", [], |r| r.get(0))
        .unwrap_or_else(|_| "unknown".into());
    let busy_timeout_ms: i64 = conn
        .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
        .unwrap_or(0);

    let total: u64 = counts.values().sum();
    let verified = counts.get("verified_success").copied().unwrap_or(0);
    let failed = counts.get("failed").copied().unwrap_or(0);
    let unverified = counts.get("unverified").copied().unwrap_or(0);
    let chain = verify_chain(conn)?;
    Ok(json!({
        "total": total,
        "verified_success": verified,
        "failed": failed,
        "unverified": unverified,
        "verified_success_rate": if total == 0 { 0.0 } else { ((verified as f64 / total as f64) * 1000.0).round() / 1000.0 },
        "by_status": {
            "active": status_counts.get("active").copied().unwrap_or(0),
            "superseded": status_counts.get("superseded").copied().unwrap_or(0),
            "quarantined": status_counts.get("quarantined").copied().unwrap_or(0),
            "expired": status_counts.get("expired").copied().unwrap_or(0),
        },
        "distinct_projects": project_count.max(0),
        "journal_mode": journal_mode,
        "busy_timeout_ms": busy_timeout_ms,
        "chain": chain,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("orchestra-vex-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("vex.sqlite")
    }

    fn sample(
        task: &str,
        outcome: &str,
        verifier: &str,
        evidence: &str,
        tokens: Option<u64>,
    ) -> NewExperience {
        NewExperience {
            task: task.into(),
            model: "local/shared-model".into(),
            strategy: "single_agent".into(),
            outcome: outcome.into(),
            verifier: verifier.into(),
            evidence: evidence.into(),
            tokens,
            latency_ms: Some(120),
        }
    }

    #[test]
    fn verified_success_requires_independent_evidence() {
        let db = temp_db("rules");
        let conn = open(&db).unwrap();
        assert!(add_experience(
            &conn,
            &sample(
                "fix rust borrow checker error",
                "verified_success",
                "",
                "tests passed",
                None
            )
        )
        .is_err());
        assert!(add_experience(
            &conn,
            &sample(
                "fix rust borrow checker error",
                "verified_success",
                "self",
                "model says ok",
                None
            )
        )
        .is_err());
        assert!(add_experience(
            &conn,
            &sample(
                "fix rust borrow checker error",
                "verified_success",
                "model",
                "looks right",
                None
            )
        )
        .is_err());
        assert!(add_experience(
            &conn,
            &sample(
                "fix rust borrow checker error",
                "verified_success",
                "cargo-test",
                "",
                None
            )
        )
        .is_err());
        assert!(add_experience(
            &conn,
            &sample("x", "probably_fine", "cargo-test", "ok", None)
        )
        .is_err());
        assert!(add_experience(&conn, &sample("   ", "unverified", "", "", None)).is_err());
        let rec = add_experience(
            &conn,
            &sample(
                "fix rust borrow checker error",
                "failed",
                "",
                "tests failed",
                None,
            ),
        )
        .unwrap();
        assert_eq!(rec.outcome, "failed");
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn recommend_reuses_only_verified_similar_experience() {
        let db = temp_db("recommend");
        let conn = open(&db).unwrap();
        add_experience(
            &conn,
            &sample(
                "Add rate limiting and bearer auth to the loopback HTTP server",
                "verified_success",
                "cargo-test",
                "rust-core tests passed (12/12)",
                Some(900),
            ),
        )
        .unwrap();
        add_experience(
            &conn,
            &sample(
                "Add rate limiting and bearer auth to the loopback HTTP server now",
                "failed",
                "cargo-test",
                "2 tests failed",
                Some(100),
            ),
        )
        .unwrap();
        add_experience(
            &conn,
            &sample(
                "Add rate limiting and bearer auth to the loopback HTTP gateway server",
                "unverified",
                "",
                "not checked",
                Some(50),
            ),
        )
        .unwrap();
        add_experience(
            &conn,
            &sample(
                "Design a poster for the school science fair",
                "verified_success",
                "human-review",
                "approved by reviewer",
                Some(70),
            ),
        )
        .unwrap();

        let rec = recommend(
            &conn,
            "Add rate limiting and bearer auth to the loopback HTTP server",
            3,
        )
        .unwrap();
        assert_eq!(rec["reuse_recommended"], true);
        let matches = rec["matches"].as_array().unwrap();
        assert_eq!(
            matches.len(),
            1,
            "only verified + similar records may match: {matches:?}"
        );
        assert_eq!(matches[0]["verifier"], "cargo-test");
        assert_eq!(matches[0]["exact_task_match"], true);

        let rec = recommend(
            &conn,
            "Add bearer auth and rate limiting to the loopback HTTP server",
            3,
        )
        .unwrap();
        assert_eq!(rec["reuse_recommended"], true);
        assert_eq!(rec["matches"][0]["exact_task_match"], false);

        let rec = recommend(&conn, "Write a haiku about autumn leaves", 3).unwrap();
        assert_eq!(rec["reuse_recommended"], false);
        assert!(rec["matches"].as_array().unwrap().is_empty());

        let stats = stats(&conn).unwrap();
        assert_eq!(stats["total"], 4);
        assert_eq!(stats["verified_success"], 2);
        assert_eq!(stats["failed"], 1);
        assert_eq!(stats["unverified"], 1);
        assert_eq!(stats["chain"]["valid"], true);
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn hash_chain_detects_database_tampering() {
        let db = temp_db("tamper");
        let conn = open(&db).unwrap();
        add_experience(
            &conn,
            &sample("task one", "verified_success", "cargo-test", "ok", Some(10)),
        )
        .unwrap();
        add_experience(&conn, &sample("task two", "failed", "", "boom", Some(20))).unwrap();
        assert_eq!(verify_chain(&conn).unwrap()["valid"], true);
        assert_eq!(verify_chain(&conn).unwrap()["entries"], 2);

        conn.execute("UPDATE experiences SET outcome = 'verified_success', verifier = 'cargo-test', evidence = 'ok' WHERE id = 2", [])
            .unwrap();
        let report = verify_chain(&conn).unwrap();
        assert_eq!(report["valid"], false);
        assert_eq!(report["first_invalid_id"], 2);

        conn.execute("DELETE FROM experiences WHERE id = 2", [])
            .unwrap();
        assert_eq!(verify_chain(&conn).unwrap()["valid"], true);
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn lifecycle_quarantine_delete_expire_and_provenance() {
        let db = temp_db("lifecycle");
        let conn = open(&db).unwrap();
        let task = "Add rate limiting and bearer auth to the loopback HTTP server";
        let a = add_experience(
            &conn,
            &sample(
                task,
                "verified_success",
                "cargo-test",
                "tests passed",
                Some(10),
            ),
        )
        .unwrap();
        let b = add_experience(
            &conn,
            &sample(
                task,
                "verified_success",
                "ci-runner",
                "job 123 green",
                Some(20),
            ),
        )
        .unwrap();
        let c = add_experience(&conn, &sample(task, "failed", "", "boom", Some(30))).unwrap();

        quarantine_experience(&conn, a.id, "suspected bad advice").unwrap();
        let rec = recommend(&conn, task, 5).unwrap();
        let matches = rec["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["id"], b.id);
        assert_eq!(matches[0]["provenance"]["record_id"], b.id);
        assert_eq!(matches[0]["provenance"]["verifier"], "ci-runner");
        assert_eq!(rec["advisory_only"], true);
        assert_eq!(rec["policy_authority"], "shield");
        assert_eq!(verify_chain(&conn).unwrap()["valid"], true);

        conn.execute("UPDATE experiences SET created_at_unix = 1", [])
            .unwrap();
        let rows = list_experiences(&conn, 10, None).unwrap();
        let mut prev = "0".repeat(64);
        for rec in rows.iter().rev() {
            let fields = NewExperience {
                task: rec.task.clone(),
                model: rec.model.clone(),
                strategy: rec.strategy.clone(),
                outcome: rec.outcome.clone(),
                verifier: rec.verifier.clone(),
                evidence: rec.evidence.clone(),
                tokens: rec.tokens,
                latency_ms: rec.latency_ms,
            };
            let h = entry_hash(&prev, 1, &rec.task_hash, &fields);
            conn.execute(
                "UPDATE experiences SET prev_hash = ?1, entry_hash = ?2 WHERE id = ?3",
                params![prev, h, rec.id],
            )
            .unwrap();
            prev = h;
        }
        assert_eq!(verify_chain(&conn).unwrap()["valid"], true);
        let exp = expire_experiences(&conn, 60, true).unwrap();
        assert_eq!(exp["expired"], 1);
        let stats_after = stats(&conn).unwrap();
        assert_eq!(stats_after["chain"]["valid"], true);

        delete_experience(&conn, b.id).unwrap();
        assert_eq!(
            verify_chain(&conn).unwrap()["valid"],
            true,
            "chain must verify after delete/rehash"
        );
        let remaining = list_experiences(&conn, 10, None).unwrap();
        assert!(remaining.iter().all(|r| r.id != b.id));
        assert!(remaining.iter().any(|r| r.id == c.id));

        assert!(delete_experience(&conn, 999_999).is_err());
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn malicious_records_tampering_and_secret_redaction() {
        let db = temp_db("malicious");
        let conn = open(&db).unwrap();
        for verifier in [
            " Self ",
            "SELF-CLAIM",
            "assistant",
            "AGENT",
            "claude",
            "unverified",
        ] {
            assert!(
                add_experience(
                    &conn,
                    &sample("task", "verified_success", verifier, "model says ok", None)
                )
                .is_err(),
                "verifier {verifier} should be rejected"
            );
        }
        let rec = add_experience(
            &conn,
            &sample(
                "task with token ghp_abcdefgh12345678 in text",
                "verified_success",
                "cargo-test",
                "passed with password=hunter2 and Bearer abcdef1234567890xyz",
                None,
            ),
        )
        .unwrap();
        assert!(!rec.task.contains("ghp_abcdefgh12345678"), "{}", rec.task);
        assert!(!rec.evidence.contains("hunter2"));
        assert!(!rec.evidence.contains("abcdef1234567890xyz"));
        assert!(rec.evidence.contains("[REDACTED]"));

        let ok = recommend(&conn, "task with token in text", 3).unwrap();
        assert_eq!(ok["reuse_recommended"], true);
        assert_eq!(ok["policy_authority"], "shield");

        let failed = add_experience(
            &conn,
            &sample("task with token in text", "failed", "", "bad", None),
        )
        .unwrap();
        conn.execute(
            "UPDATE experiences SET outcome = 'verified_success', verifier = 'forged', evidence = 'forged' WHERE id = ?1",
            params![failed.id],
        )
        .unwrap();
        let tampered = recommend(&conn, "task with token in text", 3).unwrap();
        assert_eq!(tampered["reuse_recommended"], false);
        assert_eq!(tampered["chain_valid"], false);
        assert!(tampered["matches"].as_array().unwrap().is_empty());
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn fts5_search_ranks_and_sanitizes_queries() {
        let db = temp_db("fts5");
        let conn = open(&db).unwrap();
        let a = add_experience(
            &conn,
            &sample(
                "Calculate deterministic arithmetic multiplication 42 * 13",
                "verified_success",
                "deterministic-recompute",
                "exact product 546 verified with 0 tokens",
                Some(0),
            ),
        )
        .unwrap();
        let _b = add_experience(
            &conn,
            &sample(
                "Inspect GGUF v3 header metadata for Qwen2.5",
                "verified_success",
                "gguf-header-parser",
                "24 blocks 32768 context",
                Some(0),
            ),
        )
        .unwrap();
        let hits = search_experiences(&conn, "multiplication 546", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, a.id);

        let safe = search_experiences(&conn, "Qwen2.5: (***) --", 10).unwrap();
        assert_eq!(safe.len(), 1);
        assert!(safe[0].task.contains("GGUF"));
        let op_safe = search_experiences(&conn, "\"OR\" NOT NEAR/3 (***)", 10).unwrap();
        assert!(op_safe.is_empty());

        delete_experience(&conn, a.id).unwrap();
        let after_del = search_experiences(&conn, "multiplication", 10).unwrap();
        assert!(after_del.is_empty());
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn filtered_search_supersede_history_wal_and_audit_verify() {
        let db = temp_db("m3-filtered");
        let conn = open(&db).unwrap();
        let audit_log = db.parent().unwrap().join("vex-audit.jsonl");

        let mut s1 = sample(
            "Optimize SQLite FTS5 indexing for Continuum",
            "verified_success",
            "cargo-test",
            "initial benchmark 18ms",
            Some(120),
        );
        s1.model = "qwen2.5:0.5b".into();
        let r1 = add_experience_with_provenance(
            &conn,
            &s1,
            &ExperienceProvenance {
                project_id: Some("continuum-alpha".into()),
                source_uri: Some("rust-core/src/vex.rs".into()),
                session_id: Some("sess-1".into()),
                actor: Some("team-b".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r1.revision, 1);

        let mut s2 = sample(
            "Optimize SQLite FTS5 indexing with WAL and busy_timeout",
            "verified_success",
            "cargo-test",
            "WAL benchmark 4ms",
            Some(95),
        );
        s2.model = "qwen2.5:7b".into();
        let r2 = supersede_experience(
            &conn,
            r1.id,
            &s2,
            ExperienceProvenance {
                project_id: Some("continuum-alpha".into()),
                source_uri: Some("rust-core/src/vex.rs".into()),
                session_id: Some("sess-2".into()),
                actor: Some("team-b".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r2.revision, 2);
        assert_eq!(r2.supersedes_id, Some(r1.id));

        let mut s3 = sample(
            "Optimize SQLite FTS5 indexing in other project",
            "failed",
            "",
            "timeout",
            Some(40),
        );
        s3.model = "qwen2.5:0.5b".into();
        let _r3 = add_experience_with_provenance(
            &conn,
            &s3,
            &ExperienceProvenance {
                project_id: Some("other-proj".into()),
                ..Default::default()
            },
        )
        .unwrap();

        // Revision history tracks v1 -> v2 and v1 is marked superseded.
        let history = revision_history(&conn, r2.id).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].id, r1.id);
        assert_eq!(history[0].status, "superseded");
        assert_eq!(history[1].id, r2.id);
        assert_eq!(history[1].status, "active");

        // Recommend excludes superseded records and returns only active v2.
        let rec = recommend(
            &conn,
            "Optimize SQLite FTS5 indexing with WAL and busy_timeout",
            5,
        )
        .unwrap();
        let matches = rec["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["id"], r2.id);

        // Structured filter narrows by outcome, model, project_id.
        let filtered = search_experiences_filtered(
            &conn,
            "SQLite FTS5",
            &VexFilter {
                outcome: Some("verified_success".into()),
                model: Some("qwen2.5:7b".into()),
                project_id: Some("continuum-alpha".into()),
                status: Some("active".into()),
                limit: 10,
            },
        )
        .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, r2.id);

        let stats_v = stats(&conn).unwrap();
        assert_eq!(stats_v["journal_mode"], "wal");
        assert_eq!(stats_v["busy_timeout_ms"], VEX_BUSY_TIMEOUT_MS);
        assert_eq!(stats_v["by_status"]["superseded"], 1);
        assert_eq!(stats_v["distinct_projects"], 2);

        let verified = verify_chain_with_audit(&conn, Some(&audit_log), "vex-test").unwrap();
        assert_eq!(verified["valid"], true);
        assert_eq!(verified["audit_logged"], true);
        assert!(audit_log.is_file());

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn vex_persistent_vectors_rank_by_cosine_similarity() {
        let db = std::env::temp_dir()
            .join(format!("orch-vex-vec-{}", std::process::id()))
            .join("vex.db");
        let _ = fs::remove_dir_all(db.parent().unwrap());
        let conn = open(&db).unwrap();
        let r1 = add_experience(
            &conn,
            &NewExperience {
                task: "fix rust borrow checker lifetime".into(),
                model: "qwen2.5:0.5b".into(),
                strategy: "explicit lifetime".into(),
                outcome: "verified_success".into(),
                verifier: "cargo-test".into(),
                evidence: "ok".into(),
                tokens: Some(120),
                latency_ms: Some(300),
            },
        )
        .unwrap();
        let r2 = add_experience(
            &conn,
            &NewExperience {
                task: "configure android gradle ndk".into(),
                model: "qwen2.5:0.5b".into(),
                strategy: "ndk r27c".into(),
                outcome: "verified_success".into(),
                verifier: "gradle-test".into(),
                evidence: "ok".into(),
                tokens: Some(140),
                latency_ms: Some(400),
            },
        )
        .unwrap();
        upsert_embedding(&conn, r1.id, "sqlite-vec-f32", &[0.95, 0.05, 0.0]).unwrap();
        upsert_embedding(&conn, r2.id, "sqlite-vec-f32", &[0.05, 0.95, 0.0]).unwrap();
        assert!(upsert_embedding(&conn, r1.id, "sqlite-vec-f32", &[]).is_err());

        let hits = vector_search(&conn, &[1.0, 0.0, 0.0], 2).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].0, r1.id);
        assert!(hits[0].1 > hits[1].1);

        // Verify ACTUAL native sqlite-vec C extension execution (vec_version + vec0 KNN)
        let ver = sqlite_vec_version(&conn).expect("native sqlite-vec must be active");
        assert!(ver.starts_with("v0."), "unexpected sqlite-vec version: {ver}");
        native_vec0_upsert(&conn, r1.id, &[0.95, 0.05, 0.0]).unwrap();
        native_vec0_upsert(&conn, r2.id, &[0.05, 0.95, 0.0]).unwrap();
        let vec0_hits = native_vec0_search(&conn, &[1.0, 0.0, 0.0], 2).unwrap();
        assert_eq!(vec0_hits.len(), 2);
        assert_eq!(vec0_hits[0].0, r1.id);
        assert!(vec0_hits[0].1 < vec0_hits[1].1); // L2/cosine distance: smaller is closer

        let _ = fs::remove_dir_all(db.parent().unwrap());
    }
}

static SQLITE_VEC_ONCE: std::sync::Once = std::sync::Once::new();

/// Register the native `asg017/sqlite-vec` C extension (`sqlite3_vec_init`) with
/// SQLite's auto-extension list so every `rusqlite::Connection` supports `vec0`.
pub fn init_sqlite_vec_extension() {
    SQLITE_VEC_ONCE.call_once(|| unsafe {
        type AutoExtFn = unsafe extern "C" fn(
            *mut rusqlite::ffi::sqlite3,
            *mut *mut std::os::raw::c_char,
            *const rusqlite::ffi::sqlite3_api_routines,
        ) -> std::os::raw::c_int;
        let func: AutoExtFn =
            std::mem::transmute(sqlite_vec::sqlite3_vec_init as *const ());
        rusqlite::ffi::sqlite3_auto_extension(Some(func));
    });
}

/// Query the live native `sqlite-vec` C extension version (`SELECT vec_version()`).
pub fn sqlite_vec_version(conn: &Connection) -> std::result::Result<String, String> {
    conn.query_row("SELECT vec_version()", [], |r| r.get::<_, String>(0))
        .map_err(|e| format!("sqlite-vec extension query failed: {e}"))
}

fn ensure_vec0_table(conn: &Connection, dims: usize) -> std::result::Result<String, String> {
    if dims == 0 || dims > 8192 {
        return Err("vec0 dimensions must be between 1 and 8192".into());
    }
    let tbl = format!("experience_vec0_{dims}");
    conn.execute_batch(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {tbl} USING vec0(experience_id integer primary key, embedding float[{dims}]);"
    ))
    .map_err(|e| format!("cannot initialize native vec0 table {tbl}: {e}"))?;
    Ok(tbl)
}

/// Insert or replace an f32 vector into the native `sqlite-vec` `vec0` virtual table.
pub fn native_vec0_upsert(
    conn: &Connection,
    experience_id: i64,
    vector: &[f32],
) -> std::result::Result<(), String> {
    if vector.iter().any(|v| !v.is_finite()) {
        return Err("vec0 vector contains NaN or infinite values".into());
    }
    let tbl = ensure_vec0_table(conn, vector.len())?;
    let blob = encode_f32_le(vector);
    conn.execute(
        &format!("DELETE FROM {tbl} WHERE experience_id = ?1"),
        params![experience_id],
    )
    .map_err(|e| format!("vec0 delete prior failed: {e}"))?;
    conn.execute(
        &format!("INSERT INTO {tbl}(experience_id, embedding) VALUES (?1, ?2)"),
        params![experience_id, blob],
    )
    .map_err(|e| format!("vec0 insert failed: {e}"))?;
    Ok(())
}

/// Execute a native `sqlite-vec` `vec0` KNN query (`MATCH ? AND k = ?`), returning
/// `(experience_id, distance)` ordered by ascending distance.
pub fn native_vec0_search(
    conn: &Connection,
    query: &[f32],
    limit: usize,
) -> std::result::Result<Vec<(i64, f64)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let tbl = ensure_vec0_table(conn, query.len())?;
    let blob = encode_f32_le(query);
    let k = limit.clamp(1, 100) as i64;
    let mut stmt = conn
        .prepare(&format!(
            "SELECT experience_id, distance FROM {tbl} WHERE embedding MATCH ?1 AND k = ?2 ORDER BY distance"
        ))
        .map_err(|e| format!("vec0 prepare failed: {e}"))?;
    let rows = stmt
        .query_map(params![blob, k], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))
        })
        .map_err(|e| format!("vec0 query failed: {e}"))?;
    Ok(rows.flatten().collect())
}

/// Encode an f32 vector into the exact little-endian binary BLOB layout used by
/// `asg017/sqlite-vec` (`vec0` float[N]), allowing seamless migration or extension loading.
pub fn encode_f32_le(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &v in vec {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn decode_f32_le(blob: &[u8]) -> Option<Vec<f32>> {
    if blob.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(blob.len() / 4);
    for chunk in blob.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Some(out)
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom == 0.0 {
        0.0
    } else {
        dot / denom
    }
}

/// Persist an f32 embedding for an experience row in `sqlite-vec`-compatible binary layout.
pub fn upsert_embedding(
    conn: &Connection,
    experience_id: i64,
    model: &str,
    vector: &[f32],
) -> std::result::Result<(), String> {
    if vector.is_empty() || vector.len() > 8192 {
        return Err("embedding vector dimensions must be between 1 and 8192".into());
    }
    if vector.iter().any(|v| !v.is_finite()) {
        return Err("embedding vector contains NaN or infinite values".into());
    }
    let blob = encode_f32_le(vector);
    conn.execute(
        "INSERT INTO experience_vectors (experience_id, dims, model, vector_blob)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(experience_id) DO UPDATE SET
           dims = excluded.dims,
           model = excluded.model,
           vector_blob = excluded.vector_blob",
        params![experience_id, vector.len() as i64, model, blob],
    )
    .map_err(|e| format!("cannot store experience embedding: {e}"))?;
    // Mirror into native sqlite-vec vec0 virtual table for C-accelerated KNN retrieval.
    let _ = native_vec0_upsert(conn, experience_id, vector);
    Ok(())
}

/// Search persisted `verified_success` active experience vectors, preferring the
/// native `sqlite-vec` `vec0` C extension and falling back to pure-Rust cosine scan.
pub fn vector_search(
    conn: &Connection,
    query: &[f32],
    limit: usize,
) -> std::result::Result<Vec<(i64, f32)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let k = limit.clamp(1, 100);
    if let Ok(vec0_hits) = native_vec0_search(conn, query, k) {
        if !vec0_hits.is_empty() {
            // Convert L2 distance to monotonic similarity score (1 / (1 + d))
            // while filtering to active verified_success rows.
            let mut out = Vec::with_capacity(vec0_hits.len());
            for (eid, dist) in vec0_hits {
                let ok: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM experiences WHERE id = ?1 AND status = 'active' AND outcome = 'verified_success'",
                        params![eid],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                if ok > 0 {
                    out.push((eid, (1.0 / (1.0 + dist.max(0.0))) as f32));
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }
    let mut stmt = conn
        .prepare(
            "SELECT v.experience_id, v.vector_blob
             FROM experience_vectors v
             JOIN experiences e ON e.id = v.experience_id
             WHERE e.status = 'active' AND e.outcome = 'verified_success' AND v.dims = ?1",
        )
        .map_err(|e| format!("cannot query experience vectors: {e}"))?;
    let rows = stmt
        .query_map(params![query.len() as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))
        })
        .map_err(|e| format!("cannot iterate experience vectors: {e}"))?;
    let mut scored: Vec<(i64, f32)> = Vec::new();
    for row in rows.flatten() {
        if let Some(vec) = decode_f32_le(&row.1) {
            scored.push((row.0, cosine_similarity(query, &vec)));
        }
    }
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit.clamp(1, 100));
    Ok(scored)
}

// ============================================================================
// V18.3 Phase 6 — ECC-Adapted Level-6-Verified Procedure Ledger
// Upstream reference: https://github.com/affaan-m/ECC (MIT, commit e9d7b7fe)
//   skills/continuous-learning-v2/scripts/instinct-cli.py
// Every learned procedure MUST pass Level 6 independent verification before
// promotion; supports explicit provenance, versioning, contradiction checks,
// and user-controlled rollback/removal without a competing database.
// ============================================================================

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VerifiedProcedure {
    pub id: String,
    pub version: u32,
    pub domain: String,
    pub trigger: String,
    pub action: String,
    pub provenance: String,
    pub level6_verified: bool,
    pub evidence_passes: u32,
    pub evidence_failures: u32,
    pub active: bool,
}

impl VerifiedProcedure {
    pub fn empirical_confidence(&self) -> f64 {
        let total = self.evidence_passes.saturating_add(self.evidence_failures);
        if total == 0 {
            return 0.0;
        }
        (self.evidence_passes as f64) / (total as f64)
    }
}

#[derive(Clone, Debug, Default)]
pub struct VerifiedProcedureLedger {
    procedures: Vec<VerifiedProcedure>,
}

impl VerifiedProcedureLedger {
    pub fn promote(&mut self, mut proc_entry: VerifiedProcedure) -> std::result::Result<(), String> {
        if !proc_entry.level6_verified || proc_entry.evidence_passes == 0 {
            return Err(format!(
                "Procedure '{}' rejected: Level 6 independent verification with >=1 evidence pass required",
                proc_entry.id
            ));
        }
        if proc_entry.provenance.trim().is_empty() {
            return Err("Explicit provenance is required".into());
        }
        // Contradiction check: same domain+trigger with conflicting active action
        if let Some(prev) = self.procedures.iter().find(|p| {
            p.active
                && p.domain == proc_entry.domain
                && p.trigger == proc_entry.trigger
                && p.action != proc_entry.action
                && p.id != proc_entry.id
        }) {
            return Err(format!(
                "Contradiction detected against active procedure '{}' (v{})",
                prev.id, prev.version
            ));
        }
        let next_ver = self
            .procedures
            .iter()
            .filter(|p| p.id == proc_entry.id)
            .map(|p| p.version)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        for p in &mut self.procedures {
            if p.id == proc_entry.id {
                p.active = false;
            }
        }
        proc_entry.version = next_ver;
        proc_entry.active = true;
        self.procedures.push(proc_entry);
        Ok(())
    }

    pub fn rollback(&mut self, id: &str) -> std::result::Result<u32, String> {
        let mut versions: Vec<usize> = self
            .procedures
            .iter()
            .enumerate()
            .filter(|(_, p)| p.id == id)
            .map(|(i, _)| i)
            .collect();
        if versions.len() < 2 {
            return Err(format!("No prior version to roll back for '{id}'"));
        }
        versions.sort_by_key(|&i| self.procedures[i].version);
        let cur_idx = *versions.last().unwrap();
        let prev_idx = versions[versions.len() - 2];
        self.procedures[cur_idx].active = false;
        self.procedures[prev_idx].active = true;
        Ok(self.procedures[prev_idx].version)
    }

    pub fn remove(&mut self, id: &str) -> usize {
        let before = self.procedures.len();
        self.procedures.retain(|p| p.id != id);
        before.saturating_sub(self.procedures.len())
    }

    pub fn active(&self) -> Vec<&VerifiedProcedure> {
        self.procedures.iter().filter(|p| p.active).collect()
    }
}

#[cfg(test)]
mod v18_3_ecc_ledger_tests {
    use super::*;

    #[test]
    fn ecc_procedure_ledger_requires_level6_detects_contradictions_and_rolls_back() {
        let mut ledger = VerifiedProcedureLedger::default();
        let unverified = VerifiedProcedure {
            id: "p1".into(),
            version: 0,
            domain: "rust".into(),
            trigger: "overflow".into(),
            action: "use saturating_add".into(),
            provenance: "cargo_test".into(),
            level6_verified: false,
            evidence_passes: 0,
            evidence_failures: 0,
            active: false,
        };
        assert!(ledger.promote(unverified).is_err());

        let v1 = VerifiedProcedure {
            id: "p1".into(),
            version: 0,
            domain: "rust".into(),
            trigger: "overflow".into(),
            action: "use saturating_add".into(),
            provenance: "v18.3-test-run-1".into(),
            level6_verified: true,
            evidence_passes: 5,
            evidence_failures: 0,
            active: false,
        };
        assert!(ledger.promote(v1).is_ok());

        // Contradictory procedure under a different ID must be rejected
        let conflict = VerifiedProcedure {
            id: "p2".into(),
            version: 0,
            domain: "rust".into(),
            trigger: "overflow".into(),
            action: "disable overflow-checks".into(),
            provenance: "bad-run".into(),
            level6_verified: true,
            evidence_passes: 1,
            evidence_failures: 0,
            active: false,
        };
        assert!(ledger.promote(conflict).is_err());

        // Version 2 upgrade + rollback to version 1
        let v2 = VerifiedProcedure {
            id: "p1".into(),
            version: 0,
            domain: "rust".into(),
            trigger: "overflow".into(),
            action: "use checked_add with error".into(),
            provenance: "v18.3-test-run-2".into(),
            level6_verified: true,
            evidence_passes: 8,
            evidence_failures: 1,
            active: false,
        };
        assert!(ledger.promote(v2).is_ok());
        assert_eq!(ledger.active()[0].version, 2);
        assert_eq!(ledger.rollback("p1").unwrap(), 1);
        assert_eq!(ledger.active()[0].version, 1);
        assert_eq!(ledger.remove("p1"), 2);
    }
}
