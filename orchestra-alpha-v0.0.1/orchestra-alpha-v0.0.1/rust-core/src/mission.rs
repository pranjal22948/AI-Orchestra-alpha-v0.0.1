// SPDX-License-Identifier: Apache-2.0
//! Orchestra Mission Engine (Project Genesis Wave 1).
//!
//! Durable SQLite-backed mission records with transactional 12-state lifecycle
//! validation, dependency edges, bounded request/resource budgets, safe
//! checkpoints, and restart recovery.
#![allow(dead_code)]

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MISSION_STATES: [&str; 12] = [
    "draft",
    "planning",
    "ready",
    "running",
    "waiting_approval",
    "waiting_dependency",
    "paused",
    "verifying",
    "completed",
    "failed",
    "cancelled",
    "blocked",
];

pub const MAX_MISSIONS: usize = 500;
pub const MAX_TASKS_PER_MISSION: usize = 64;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn is_valid_state(s: &str) -> bool {
    MISSION_STATES.contains(&s)
}

/// Authoritative transition table preventing invalid or unsafe state jumps.
pub fn can_transition(from: &str, to: &str) -> bool {
    if from == to {
        return false;
    }
    matches!(
        (from, to),
        ("draft", "planning" | "ready" | "cancelled" | "blocked")
            | ("planning", "ready" | "blocked" | "cancelled" | "paused")
            | ("ready", "running" | "waiting_approval" | "waiting_dependency" | "paused" | "blocked" | "cancelled")
            | ("running", "waiting_approval" | "waiting_dependency" | "paused" | "verifying" | "failed" | "cancelled" | "blocked")
            | ("waiting_approval", "running" | "ready" | "paused" | "cancelled" | "blocked")
            | ("waiting_dependency", "ready" | "running" | "paused" | "blocked" | "cancelled")
            | ("paused", "ready" | "running" | "cancelled" | "blocked")
            | ("verifying", "completed" | "failed" | "running" | "blocked" | "cancelled")
            | ("blocked", "ready" | "planning" | "cancelled")
            | ("failed", "ready" | "planning" | "cancelled")
    )
}

pub fn open_db(path: &Path) -> Result<Connection, String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create mission db dir: {e}"))?;
        }
    }
    let conn =
        Connection::open(path).map_err(|e| format!("cannot open mission db {}: {e}", path.display()))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS missions (
            id TEXT PRIMARY KEY,
            owner TEXT NOT NULL,
            objective TEXT NOT NULL,
            project_scope TEXT NOT NULL,
            priority TEXT NOT NULL DEFAULT 'normal',
            state TEXT NOT NULL DEFAULT 'draft',
            request_budget INTEGER NOT NULL DEFAULT 10,
            requests_used INTEGER NOT NULL DEFAULT 0,
            token_budget INTEGER NOT NULL DEFAULT 4096,
            tokens_used INTEGER NOT NULL DEFAULT 0,
            permission_scope TEXT NOT NULL DEFAULT 'observer',
            acceptance_json TEXT NOT NULL DEFAULT '[]',
            checkpoint_note TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS mission_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            mission_id TEXT NOT NULL,
            from_state TEXT,
            to_state TEXT NOT NULL,
            reason TEXT NOT NULL,
            ts_unix INTEGER NOT NULL,
            FOREIGN KEY(mission_id) REFERENCES missions(id)
        );
        CREATE TABLE IF NOT EXISTS mission_tasks (
            id TEXT NOT NULL,
            mission_id TEXT NOT NULL,
            title TEXT NOT NULL,
            command_kind TEXT NOT NULL,
            payload TEXT NOT NULL DEFAULT '',
            depends_on_json TEXT NOT NULL DEFAULT '[]',
            assigned_agent TEXT NOT NULL DEFAULT 'reflex',
            state TEXT NOT NULL DEFAULT 'pending',
            output_preview TEXT NOT NULL DEFAULT '',
            verified INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY(mission_id, id),
            FOREIGN KEY(mission_id) REFERENCES missions(id)
        );
        CREATE INDEX IF NOT EXISTS idx_mission_events_mid ON mission_events(mission_id);",
    )
    .map_err(|e| format!("cannot initialize mission schema: {e}"))?;
    Ok(conn)
}

pub fn create_mission(
    conn: &Connection,
    id: &str,
    owner: &str,
    objective: &str,
    project_scope: &str,
    priority: &str,
    request_budget: u64,
    token_budget: u64,
    permission_scope: &str,
    acceptance: &[String],
) -> Result<Value, String> {
    let id = id.trim();
    let objective = objective.trim();
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
        return Err("invalid mission id".into());
    }
    if objective.is_empty() || objective.len() > 2000 {
        return Err("objective must be 1..=2000 bytes".into());
    }
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM missions", [], |r| r.get(0))
        .unwrap_or(0);
    if count as usize >= MAX_MISSIONS {
        return Err(format!("mission cap ({MAX_MISSIONS}) reached"));
    }
    let now = now_unix();
    let acc_json = serde_json::to_string(acceptance).unwrap_or_else(|_| "[]".into());
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("tx error: {e}"))?;
    tx.execute(
        "INSERT INTO missions
         (id, owner, objective, project_scope, priority, state, request_budget, token_budget, permission_scope, acceptance_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'draft', ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            owner.trim(),
            objective,
            project_scope.trim(),
            priority.trim(),
            request_budget.min(10_000) as i64,
            token_budget.min(2_000_000) as i64,
            permission_scope.trim(),
            acc_json,
            now as i64
        ],
    )
    .map_err(|e| format!("cannot insert mission: {e}"))?;
    tx.execute(
        "INSERT INTO mission_events (mission_id, from_state, to_state, reason, ts_unix)
         VALUES (?1, NULL, 'draft', 'created via /goal', ?2)",
        params![id, now as i64],
    )
    .map_err(|e| format!("cannot log mission event: {e}"))?;
    tx.commit().map_err(|e| format!("commit failed: {e}"))?;
    get_mission(conn, id)
}

pub fn transition_mission(
    conn: &Connection,
    id: &str,
    target_state: &str,
    reason: &str,
) -> Result<Value, String> {
    let target = target_state.trim().to_ascii_lowercase();
    if !is_valid_state(&target) {
        return Err(format!("unknown mission state '{target}'"));
    }
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("tx error: {e}"))?;
    let current: Option<String> = tx
        .query_row(
            "SELECT state FROM missions WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("query failed: {e}"))?;
    let from = current.ok_or_else(|| format!("unknown mission '{id}'"))?;
    if !can_transition(&from, &target) {
        return Err(format!(
            "invalid mission transition: '{from}' -> '{target}'"
        ));
    }
    let now = now_unix();
    tx.execute(
        "UPDATE missions SET state = ?1, updated_at = ?2 WHERE id = ?3",
        params![target, now as i64, id],
    )
    .map_err(|e| format!("update failed: {e}"))?;
    tx.execute(
        "INSERT INTO mission_events (mission_id, from_state, to_state, reason, ts_unix)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, from, target, reason.trim(), now as i64],
    )
    .map_err(|e| format!("event log failed: {e}"))?;
    tx.commit().map_err(|e| format!("commit failed: {e}"))?;
    get_mission(conn, id)
}

pub fn checkpoint_mission(conn: &Connection, id: &str, note: &str) -> Result<Value, String> {
    let now = now_unix();
    let trimmed = note.trim();
    if trimmed.is_empty() || trimmed.len() > 2000 {
        return Err("checkpoint note must be 1..=2000 bytes".into());
    }
    let updated = conn
        .execute(
            "UPDATE missions SET checkpoint_note = ?1, updated_at = ?2 WHERE id = ?3",
            params![trimmed, now as i64, id],
        )
        .map_err(|e| format!("checkpoint failed: {e}"))?;
    if updated == 0 {
        return Err(format!("unknown mission '{id}'"));
    }
    conn.execute(
        "INSERT INTO mission_events (mission_id, from_state, to_state, reason, ts_unix)
         SELECT id, state, state, ?1, ?2 FROM missions WHERE id = ?3",
        params![format!("checkpoint: {trimmed}"), now as i64, id],
    )
    .map_err(|e| format!("event log failed: {e}"))?;
    get_mission(conn, id)
}

pub fn get_mission(conn: &Connection, id: &str) -> Result<Value, String> {
    let row = conn
        .query_row(
            "SELECT id, owner, objective, project_scope, priority, state,
                    request_budget, requests_used, token_budget, tokens_used,
                    permission_scope, acceptance_json, checkpoint_note, created_at, updated_at
             FROM missions WHERE id = ?1",
            params![id],
            |r| {
                let acc_s: String = r.get(11)?;
                let acc: Value = serde_json::from_str(&acc_s).unwrap_or(json!([]));
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "owner": r.get::<_, String>(1)?,
                    "objective": r.get::<_, String>(2)?,
                    "project_scope": r.get::<_, String>(3)?,
                    "priority": r.get::<_, String>(4)?,
                    "state": r.get::<_, String>(5)?,
                    "request_budget": r.get::<_, i64>(6)?,
                    "requests_used": r.get::<_, i64>(7)?,
                    "token_budget": r.get::<_, i64>(8)?,
                    "tokens_used": r.get::<_, i64>(9)?,
                    "permission_scope": r.get::<_, String>(10)?,
                    "acceptance_criteria": acc,
                    "checkpoint_note": r.get::<_, String>(12)?,
                    "created_at_unix": r.get::<_, i64>(13)?,
                    "updated_at_unix": r.get::<_, i64>(14)?,
                }))
            },
        )
        .optional()
        .map_err(|e| format!("query failed: {e}"))?
        .ok_or_else(|| format!("unknown mission '{id}'"))?;
    Ok(row)
}

pub fn list_missions(conn: &Connection, limit: usize) -> Result<Vec<Value>, String> {
    let lim = limit.clamp(1, 200) as i64;
    let mut stmt = conn
        .prepare("SELECT id FROM missions ORDER BY updated_at DESC, id ASC LIMIT ?1")
        .map_err(|e| format!("prepare failed: {e}"))?;
    let ids: Vec<String> = stmt
        .query_map(params![lim], |r| r.get(0))
        .map_err(|e| format!("query failed: {e}"))?
        .filter_map(Result::ok)
        .collect();
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        if let Ok(m) = get_mission(conn, &id) {
            out.push(m);
        }
    }
    Ok(out)
}

/// Add a bounded task node to a mission's dependency DAG.
pub fn add_task(
    conn: &Connection,
    mission_id: &str,
    task_id: &str,
    title: &str,
    command_kind: &str,
    payload: &str,
    depends_on: &[String],
    assigned_agent: &str,
) -> Result<Value, String> {
    let tid = task_id.trim();
    if tid.is_empty() || tid.len() > 64 {
        return Err("invalid task id".into());
    }
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM mission_tasks WHERE mission_id = ?1",
            params![mission_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if count as usize >= MAX_TASKS_PER_MISSION {
        return Err(format!("task cap ({MAX_TASKS_PER_MISSION}) reached"));
    }
    let deps_json = serde_json::to_string(depends_on).unwrap_or_else(|_| "[]".into());
    let now = now_unix() as i64;
    conn.execute(
        "INSERT INTO mission_tasks
         (id, mission_id, title, command_kind, payload, depends_on_json, assigned_agent, state, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8)",
        params![
            tid,
            mission_id,
            title.trim(),
            command_kind.trim(),
            payload.trim(),
            deps_json,
            assigned_agent.trim(),
            now
        ],
    )
    .map_err(|e| format!("cannot insert mission task: {e}"))?;
    Ok(json!({
        "mission_id": mission_id,
        "id": tid,
        "state": "pending",
        "depends_on": depends_on,
    }))
}

pub fn list_tasks(conn: &Connection, mission_id: &str) -> Result<Vec<Value>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, command_kind, payload, depends_on_json, assigned_agent, state, output_preview, verified, updated_at
             FROM mission_tasks WHERE mission_id = ?1 ORDER BY rowid ASC",
        )
        .map_err(|e| format!("prepare failed: {e}"))?;
    let rows = stmt
        .query_map(params![mission_id], |r| {
            let deps_s: String = r.get(4)?;
            let deps: Value = serde_json::from_str(&deps_s).unwrap_or(json!([]));
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "command_kind": r.get::<_, String>(2)?,
                "payload": r.get::<_, String>(3)?,
                "depends_on": deps,
                "assigned_agent": r.get::<_, String>(5)?,
                "state": r.get::<_, String>(6)?,
                "output_preview": r.get::<_, String>(7)?,
                "verified": r.get::<_, i64>(8)? != 0,
                "updated_at_unix": r.get::<_, i64>(9)?,
            }))
        })
        .map_err(|e| format!("query failed: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("row error: {e}"))?);
    }
    Ok(out)
}

/// Execute the next DAG-ready task whose dependencies are all `completed`.
/// Uses bounded deterministic/read-only verification only — never executes raw shell.
pub fn run_next_ready_task(conn: &Connection, mission_id: &str) -> Result<Value, String> {
    let tasks = list_tasks(conn, mission_id)?;
    let completed: std::collections::HashSet<String> = tasks
        .iter()
        .filter(|t| t["state"] == "completed")
        .filter_map(|t| t["id"].as_str().map(String::from))
        .collect();
    let ready = tasks.iter().find(|t| {
        if t["state"] != "pending" {
            return false;
        }
        t["depends_on"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .all(|d| completed.contains(d))
            })
            .unwrap_or(true)
    });
    let Some(task) = ready else {
        return Ok(json!({
            "executed": false,
            "mission_id": mission_id,
            "reason": "no ready tasks (all completed or waiting on dependencies)"
        }));
    };
    let tid = task["id"].as_str().unwrap_or("").to_string();
    let kind = task["command_kind"].as_str().unwrap_or("noop");
    let payload = task["payload"].as_str().unwrap_or("");
    let (out_preview, verified) = match kind {
        "deterministic" => match crate::cascade::predict_and_cascade(payload).deterministic_answer {
            Some(ans) => (ans, true),
            None => ("not deterministic".to_string(), false),
        },
        "guardian_check" => {
            let snap = crate::guardian::collect_health_snapshot();
            (
                format!(
                    "RAM avail={} MiB, btrfs_errs={}",
                    snap["mem_available_mib"], snap["btrfs_corruption_errs"]
                ),
                true,
            )
        }
        "checkpoint" => (format!("checkpoint: {payload}"), true),
        _ => ("unsupported command_kind (safe deny)".to_string(), false),
    };
    let new_state = if verified { "completed" } else { "failed" };
    let now = now_unix() as i64;
    conn.execute(
        "UPDATE mission_tasks SET state = ?1, output_preview = ?2, verified = ?3, updated_at = ?4
         WHERE mission_id = ?5 AND id = ?6",
        params![new_state, out_preview, if verified { 1i64 } else { 0i64 }, now, mission_id, tid],
    )
    .map_err(|e| format!("task update failed: {e}"))?;
    Ok(json!({
        "executed": true,
        "mission_id": mission_id,
        "task_id": tid,
        "state": new_state,
        "output_preview": out_preview,
        "verified": verified
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir()
            .join(format!("orch-mission-{tag}-{}", std::process::id()))
            .join("missions.db");
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
        p
    }

    #[test]
    fn mission_lifecycle_transitions_and_checkpoint_recovery() {
        let db = temp_db("lifecycle");
        let conn = open_db(&db).unwrap();
        let m = create_mission(
            &conn,
            "gen-001",
            "owner",
            "Build Orchestra Mobile on Pixel 10",
            "mobile-android",
            "high",
            20,
            8192,
            "observer",
            &["APK installs on frankel".into(), "Offline math works".into()],
        )
        .unwrap();
        assert_eq!(m["state"], "draft");

        // Invalid direct jump draft -> completed must be rejected.
        assert!(transition_mission(&conn, "gen-001", "completed", "skip").is_err());

        transition_mission(&conn, "gen-001", "planning", "inspect SDK").unwrap();
        transition_mission(&conn, "gen-001", "ready", "plan approved").unwrap();
        transition_mission(&conn, "gen-001", "running", "building APK").unwrap();
        let cp = checkpoint_mission(&conn, "gen-001", "Gradle debug APK compiled").unwrap();
        assert_eq!(cp["checkpoint_note"], "Gradle debug APK compiled");
        transition_mission(&conn, "gen-001", "verifying", "running Pixel 10 QA").unwrap();
        let done = transition_mission(&conn, "gen-001", "completed", "all checks passed").unwrap();
        assert_eq!(done["state"], "completed");

        // Terminal state cannot transition back to running.
        assert!(transition_mission(&conn, "gen-001", "running", "retry").is_err());

        // Restart recovery check via fresh connection.
        drop(conn);
        let conn2 = open_db(&db).unwrap();
        let list = list_missions(&conn2, 10).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "gen-001");
        assert_eq!(list[0]["checkpoint_note"], "Gradle debug APK compiled");
        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }

    #[test]
    fn dag_scheduler_executes_tasks_in_dependency_order() {
        let db = temp_db("dag");
        let conn = open_db(&db).unwrap();
        create_mission(
            &conn,
            "dag-1",
            "owner",
            "Bounded 3-task DAG",
            "workspace",
            "high",
            10,
            2048,
            "observer",
            &["all 3 tasks verified".into()],
        )
        .unwrap();
        add_task(&conn, "dag-1", "t1", "Compute product", "deterministic", "Compute 42 * 13", &[], "reflex").unwrap();
        add_task(&conn, "dag-1", "t2", "Guardian snapshot", "guardian_check", "", &["t1".into()], "guardian").unwrap();
        add_task(&conn, "dag-1", "t3", "Final checkpoint", "checkpoint", "DAG verified", &["t2".into()], "core").unwrap();

        let r1 = run_next_ready_task(&conn, "dag-1").unwrap();
        assert_eq!(r1["task_id"], "t1");
        assert_eq!(r1["output_preview"], "546");
        assert_eq!(r1["verified"], true);

        let r2 = run_next_ready_task(&conn, "dag-1").unwrap();
        assert_eq!(r2["task_id"], "t2");
        assert_eq!(r2["verified"], true);

        let r3 = run_next_ready_task(&conn, "dag-1").unwrap();
        assert_eq!(r3["task_id"], "t3");
        assert_eq!(r3["state"], "completed");

        let r4 = run_next_ready_task(&conn, "dag-1").unwrap();
        assert_eq!(r4["executed"], false);
        let _ = std::fs::remove_dir_all(db.parent().unwrap());
    }
}
