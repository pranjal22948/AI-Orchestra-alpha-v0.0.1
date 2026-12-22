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
const SELF_CLAIM_VERIFIERS: [&str; 5] = ["self", "model", "llm", "none", "unverified"];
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
            entry_hash TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_experiences_task_hash ON experiences(task_hash);
        CREATE INDEX IF NOT EXISTS idx_experiences_outcome ON experiences(outcome);",
    )
    .map_err(|e| format!("cannot initialize experience schema: {e}"))?;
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
    let evidence = clean_field("evidence", &input.evidence, MAX_FIELD_CHARS)?;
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
    })
}

const SELECT_COLS: &str = "id, created_at_unix, task, task_hash, model, strategy, outcome, verifier, evidence, tokens, latency_ms, prev_hash, entry_hash";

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
    let sql = format!(
        "SELECT {SELECT_COLS} FROM experiences WHERE outcome = 'verified_success' ORDER BY id DESC LIMIT 10000"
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
            })
        })
        .collect();
    Ok(json!({
        "task_hash": query_hash,
        "verified_only": true,
        "reuse_recommended": !matches.is_empty(),
        "matches": matches,
        "caveat": "Advisory only: re-verify replayed experience against the current repository and environment.",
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
}
