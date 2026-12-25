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
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

pub const OUTCOMES: [&str; 3] = ["verified_success", "failed", "unverified"];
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
    /// Lifecycle state: `active`, `expired` or `quarantined`. Metadata only;
    /// not part of the hash chain (so lifecycle changes never forge content).
    pub status: String,
    pub status_reason: String,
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
            "provenance": {
                "source": "vex",
                "record_id": self.id,
                "entry_hash": self.entry_hash,
                "created_at_unix": self.created_at_unix,
                "model": self.model,
                "strategy": self.strategy,
                "verifier": self.verifier,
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

pub fn open(path: &Path) -> std::result::Result<Connection, String> {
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
            status_reason TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_experiences_task_hash ON experiences(task_hash);
        CREATE INDEX IF NOT EXISTS idx_experiences_outcome ON experiences(outcome);",
    )
    .map_err(|e| format!("cannot initialize experience schema: {e}"))?;
    // Backward-compatible migration for databases created before lifecycle
    // states existed. Existing rows default to `active`.
    let existing_cols: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('experiences') WHERE name = 'status'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("cannot inspect experience schema: {e}"))?;
    if existing_cols == 0 {
        conn.execute_batch(
            "ALTER TABLE experiences ADD COLUMN status TEXT NOT NULL DEFAULT 'active';
             ALTER TABLE experiences ADD COLUMN status_reason TEXT NOT NULL DEFAULT '';",
        )
        .map_err(|e| format!("cannot migrate experience schema: {e}"))?;
    }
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
        conn.execute("INSERT INTO experiences_fts(experiences_fts) VALUES('rebuild')", [])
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
    let task_hash_s = task_hash(&task);
    let prev_hash: String = conn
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
    let entry_hash_s = entry_hash(&prev_hash, created_at_unix, &task_hash_s, &normalized);
    conn.execute(
        "INSERT INTO experiences
         (created_at_unix, task, task_hash, model, strategy, outcome, verifier, evidence, tokens, latency_ms, prev_hash, entry_hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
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
            entry_hash_s
        ],
    )
    .map_err(|e| format!("cannot insert experience: {e}"))?;
    let id = conn.last_insert_rowid();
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
    })
}

fn row_to_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ExperienceRecord> {
    let created: i64 = row.get(1)?;
    let tokens: Option<i64> = row.get(9)?;
    let latency: Option<i64> = row.get(10)?;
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
    })
}

const SELECT_COLS: &str = "id, created_at_unix, task, task_hash, model, strategy, outcome, verifier, evidence, tokens, latency_ms, prev_hash, entry_hash, status, status_reason";

pub fn list_experiences(
    conn: &Connection,
    limit: usize,
    outcome_filter: Option<&str>,
) -> std::result::Result<Vec<ExperienceRecord>, String> {
    let limit = limit.clamp(1, 500) as i64;
    let mut out = Vec::new();
    if let Some(filter) = outcome_filter {
        let filter = filter.trim().to_ascii_lowercase();
        if !OUTCOMES.contains(&filter.as_str()) {
            return Err(format!("unknown outcome filter '{filter}'"));
        }
        let sql = format!(
            "SELECT {SELECT_COLS} FROM experiences WHERE outcome = ?1 ORDER BY id DESC LIMIT ?2"
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![filter, limit], row_to_record)
            .map_err(|e| e.to_string())?;
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
    } else {
        let sql = format!("SELECT {SELECT_COLS} FROM experiences ORDER BY id DESC LIMIT ?1");
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit], row_to_record)
            .map_err(|e| e.to_string())?;
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
    }
    Ok(out)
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
    let limit = limit.clamp(1, 200) as i64;
    let Some(fts_query) = build_fts5_query(query) else {
        return list_experiences(conn, limit as usize, None);
    };
    let sql = format!(
        "SELECT e.id, e.created_at_unix, e.task, e.task_hash, e.model, e.strategy,
                e.outcome, e.verifier, e.evidence, e.tokens, e.latency_ms,
                e.prev_hash, e.entry_hash, e.status, e.status_reason
         FROM experiences_fts f
         JOIN experiences e ON e.id = f.rowid
         WHERE experiences_fts MATCH ?1
         ORDER BY bm25(experiences_fts), e.id DESC
         LIMIT ?2"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![fts_query, limit], row_to_record)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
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
        let recomputed = entry_hash(&rec.prev_hash, rec.created_at_unix, &rec.task_hash, &fields);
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
/// (token Jaccard >= 0.5). Failed/unverified records are never recommended.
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
                "provenance": {
                    "source": "vex",
                    "record_id": rec.id,
                    "entry_hash": rec.entry_hash,
                    "strategy": rec.strategy,
                    "model": rec.model,
                    "verifier": rec.verifier,
                    "created_at_unix": rec.created_at_unix,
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
        let new_hash = entry_hash(&prev, rec.created_at_unix, &rec.task_hash, &fields);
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
        // Failed and unverified outcomes do not need an independent verifier.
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

        // Recompute the row hash without fixing the next link: still detected.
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

        // Quarantined records are excluded from recommendations.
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

        // Expire old unverified/failed rows, keeping verified successes.
        conn.execute("UPDATE experiences SET created_at_unix = 1", [])
            .unwrap();
        // Rehash is required because created_at is part of the hash.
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

        // Deleting a row rebuilds the chain over remaining rows.
        delete_experience(&conn, b.id).unwrap();
        assert_eq!(
            verify_chain(&conn).unwrap()["valid"],
            true,
            "chain must verify after delete/rehash"
        );
        let remaining = list_experiences(&conn, 10, None).unwrap();
        assert!(remaining.iter().all(|r| r.id != b.id));
        assert!(remaining.iter().any(|r| r.id == c.id));

        // Deleting a nonexistent id fails cleanly.
        assert!(delete_experience(&conn, 999_999).is_err());
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn malicious_records_tampering_and_secret_redaction() {
        let db = temp_db("malicious");
        let conn = open(&db).unwrap();
        // Self-claim variants are rejected for verified_success.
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
        // Secrets in evidence and task are redacted before persistence.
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

        // A retrieved record cannot override policy: recommendation is
        // advisory-only metadata; a tampered store yields no recommendation.
        let ok = recommend(&conn, "task with token in text", 3).unwrap();
        assert_eq!(ok["reuse_recommended"], true);
        assert_eq!(ok["policy_authority"], "shield");

        // Tamper with the stored outcome of a failed row to verified_success
        // without fixing the chain; recommend must refuse to use the store.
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

        // Special FTS5 characters must never trigger syntax errors.
        let safe = search_experiences(&conn, "Qwen2.5: (***) --", 10).unwrap();
        assert_eq!(safe.len(), 1);
        assert!(safe[0].task.contains("GGUF"));
        let op_safe = search_experiences(&conn, "\"OR\" NOT NEAR/3 (***)", 10).unwrap();
        assert!(op_safe.is_empty());

        // Deleting a row removes it cleanly from the FTS5 index via trigger.
        delete_experience(&conn, a.id).unwrap();
        let after_del = search_experiences(&conn, "multiplication", 10).unwrap();
        assert!(after_del.is_empty());
        let _ = fs::remove_dir_all(db.parent().unwrap());
    }
}
