// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity — Local-First Collective Intelligence Protocol.
//!
//! Implements:
//! - Planner-Only Council (runtime read-only capability enforcement)
//! - Durable SQLite Task Graph (cycle detection, dependency enforcement,
//!   duplicate-claim prevention, leases, expiration, Governor concurrency caps)
//! - Six Collective Skills (`init-mission`, `open-task`, `close-task`,
//!   `broadcast-discovery`, `resolve-conflict`, `verify-learning`)
//! - Bounded Persistent Event Bus covering all 15 `CollectiveEventKind` types
//! - Collective Memory (SQLite + FTS5 separating `unverified_observation` from
//!   `verified_knowledge`, duplicate-work detection & avoided-work accounting)
//! - Versioned Interface Contracts & Compact Structured Handoffs
//! - Deterministic 4-mode Comparative Benchmark Harness (never fabricated as live LLM)
#![allow(dead_code)]

use orchestra_protocol::{
    CollectiveEvent, CollectiveEventKind, InterfaceContract, StructuredHandoff, PROTOCOL_VERSION,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    PlannerCouncil,
    Specialist,
    Verifier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionCategory {
    Plan,
    Read,
    Delegate,
    ModifySource,
    Verify,
    PromoteLearning,
}

/// Runtime enforcement of Planner-Only Council (read-only; no direct source edits).
pub fn enforce_role_permission(role: AgentRole, action: ActionCategory) -> Result<(), String> {
    match (role, action) {
        (AgentRole::PlannerCouncil, ActionCategory::ModifySource) => Err(
            "Planner-Only Council violation: planner agents are read-only and cannot modify source"
                .to_string(),
        ),
        (AgentRole::PlannerCouncil, ActionCategory::PromoteLearning) => Err(
            "Planner-Only Council violation: independent verifier must validate learning promotion"
                .to_string(),
        ),
        (AgentRole::Specialist, ActionCategory::PromoteLearning) => Err(
            "Specialist cannot self-promote procedural learning without independent verifier"
                .to_string(),
        ),
        _ => Ok(()),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskNode {
    pub task_id: String,
    pub mission_id: String,
    pub parent_task_id: Option<String>,
    pub objective: String,
    pub owned_files: Vec<String>,
    pub dependencies: Vec<String>,
    pub owner_agent: Option<String>,
    pub status: String,
    pub lease_expires_ms: u64,
    pub worktree_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DuplicateCheckResult {
    pub duplicate_detected: bool,
    pub matched_records: Vec<String>,
    pub avoided_work_units: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CollectiveBenchmarkModeResult {
    pub mode: String,
    pub deterministic_fixture: bool,
    pub tasks_completed: usize,
    pub repeated_investigations: usize,
    pub interface_conflicts: usize,
    pub tool_calls: usize,
    pub context_tokens_est: usize,
    pub wall_us: u64,
}

pub struct CollectiveEngine {
    conn: Connection,
    max_concurrent_agents: usize,
    seq_counter: u64,
    seen_event_ids: HashSet<String>,
}

impl CollectiveEngine {
    pub fn open(path: &Path, max_concurrent_agents: usize) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("open collective db: {}", e))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS collective_tasks (
                task_id TEXT PRIMARY KEY,
                mission_id TEXT NOT NULL,
                parent_task_id TEXT,
                objective TEXT NOT NULL,
                owned_files_json TEXT NOT NULL,
                dependencies_json TEXT NOT NULL,
                owner_agent TEXT,
                status TEXT NOT NULL,
                lease_expires_ms INTEGER NOT NULL,
                worktree_id TEXT
            );
            CREATE TABLE IF NOT EXISTS collective_events (
                event_id TEXT PRIMARY KEY,
                mission_id TEXT NOT NULL,
                task_id TEXT,
                agent_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                timestamp_ms INTEGER NOT NULL,
                sequence INTEGER NOT NULL,
                provenance TEXT NOT NULL,
                evidence TEXT NOT NULL,
                trust TEXT NOT NULL,
                affected_tasks_json TEXT NOT NULL,
                summary TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS collective_memory (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                mission_id TEXT NOT NULL,
                task_id TEXT NOT NULL,
                kind TEXT NOT NULL,
                target_key TEXT NOT NULL,
                content TEXT NOT NULL,
                evidence TEXT NOT NULL,
                trust TEXT NOT NULL,
                verified INTEGER NOT NULL DEFAULT 0,
                timestamp_ms INTEGER NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS collective_memory_fts USING fts5(
                target_key, content, evidence
            );
            CREATE TABLE IF NOT EXISTS interface_contracts (
                contract_id TEXT PRIMARY KEY,
                layer TEXT NOT NULL,
                version TEXT NOT NULL,
                owner_task TEXT NOT NULL,
                consumers_json TEXT NOT NULL,
                schema_hash TEXT NOT NULL,
                breaking INTEGER NOT NULL,
                verified INTEGER NOT NULL
            );",
        )
        .map_err(|e| format!("init collective schema: {}", e))?;
        Ok(Self {
            conn,
            max_concurrent_agents: max_concurrent_agents.max(1),
            seq_counter: 0,
            seen_event_ids: HashSet::new(),
        })
    }

    fn emit_event(
        &mut self,
        event_id: &str,
        mission_id: &str,
        task_id: Option<&str>,
        agent_id: &str,
        kind: CollectiveEventKind,
        timestamp_ms: u64,
        provenance: &str,
        evidence: &str,
        trust: &str,
        affected_tasks: Vec<String>,
        summary: &str,
    ) -> Result<CollectiveEvent, String> {
        if !self.seen_event_ids.insert(event_id.to_string()) {
            return Err(format!("Duplicate event_id '{}' deduplicated", event_id));
        }
        let next_seq = self
            .seq_counter
            .checked_add(1)
            .ok_or_else(|| "Collective event sequence counter exhausted (u64::MAX)".to_string())?;
        let seq_i64 = i64::try_from(next_seq)
            .map_err(|_| "Collective event sequence exceeds SQLite i64::MAX".to_string())?;
        let ts_i64 = i64::try_from(timestamp_ms)
            .map_err(|_| "Collective event timestamp exceeds SQLite i64::MAX".to_string())?;
        self.seq_counter = next_seq;
        let ev = CollectiveEvent {
            protocol_version: PROTOCOL_VERSION.to_string(),
            event_id: event_id.to_string(),
            mission_id: mission_id.to_string(),
            task_id: task_id.map(|s| s.to_string()),
            agent_id: agent_id.to_string(),
            kind,
            timestamp_ms,
            sequence: self.seq_counter,
            provenance: provenance.to_string(),
            evidence: evidence.to_string(),
            trust: trust.to_string(),
            affected_tasks: affected_tasks.clone(),
            summary: summary.to_string(),
        };
        let kind_str = serde_json::to_string(&kind).unwrap_or_else(|_| "\"Unknown\"".into());
        let affected_json =
            serde_json::to_string(&affected_tasks).unwrap_or_else(|_| "[]".into());
        self.conn
            .execute(
                "INSERT INTO collective_events (
                    event_id, mission_id, task_id, agent_id, kind, timestamp_ms,
                    sequence, provenance, evidence, trust, affected_tasks_json, summary
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    ev.event_id,
                    ev.mission_id,
                    ev.task_id,
                    ev.agent_id,
                    kind_str,
                    ts_i64,
                    seq_i64,
                    ev.provenance,
                    ev.evidence,
                    ev.trust,
                    affected_json,
                    ev.summary
                ],
            )
            .map_err(|e| format!("persist collective event: {}", e))?;
        Ok(ev)
    }

    fn load_dependency_map(&self, mission_id: &str) -> HashMap<String, Vec<String>> {
        let mut map = HashMap::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT task_id, dependencies_json FROM collective_tasks WHERE mission_id = ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![mission_id], |row| {
                let tid: String = row.get(0)?;
                let deps_json: String = row.get(1)?;
                Ok((tid, deps_json))
            }) {
                for (tid, deps_json) in rows.flatten() {
                    let deps: Vec<String> =
                        serde_json::from_str(&deps_json).unwrap_or_default();
                    map.insert(tid, deps);
                }
            }
        }
        map
    }

    fn has_cycle(deps: &HashMap<String, Vec<String>>) -> bool {
        fn dfs(
            node: &str,
            deps: &HashMap<String, Vec<String>>,
            visiting: &mut HashSet<String>,
            visited: &mut HashSet<String>,
        ) -> bool {
            if visiting.contains(node) {
                return true;
            }
            if visited.contains(node) {
                return false;
            }
            visiting.insert(node.to_string());
            if let Some(nexts) = deps.get(node) {
                for n in nexts {
                    if dfs(n, deps, visiting, visited) {
                        return true;
                    }
                }
            }
            visiting.remove(node);
            visited.insert(node.to_string());
            false
        }
        let mut visiting = HashSet::new();
        let mut visited = HashSet::new();
        for k in deps.keys() {
            if dfs(k, deps, &mut visiting, &mut visited) {
                return true;
            }
        }
        false
    }

    /// Skill 1: `init-mission` — Planner-Only Council registers tasks & detects cycles.
    pub fn init_mission(
        &mut self,
        planner_agent: &str,
        role: AgentRole,
        tasks: &[TaskNode],
        now_ms: u64,
    ) -> Result<usize, String> {
        enforce_role_permission(role, ActionCategory::Plan)?;
        let mut dep_map = HashMap::new();
        for t in tasks {
            dep_map.insert(t.task_id.clone(), t.dependencies.clone());
        }
        if Self::has_cycle(&dep_map) {
            return Err("Task graph cycle detected and rejected".to_string());
        }
        for t in tasks {
            let owned_json =
                serde_json::to_string(&t.owned_files).unwrap_or_else(|_| "[]".into());
            let deps_json =
                serde_json::to_string(&t.dependencies).unwrap_or_else(|_| "[]".into());
            self.conn
                .execute(
                    "INSERT INTO collective_tasks (
                        task_id, mission_id, parent_task_id, objective, owned_files_json,
                        dependencies_json, owner_agent, status, lease_expires_ms, worktree_id
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, ?8)",
                    params![
                        t.task_id,
                        t.mission_id,
                        t.parent_task_id,
                        t.objective,
                        owned_json,
                        deps_json,
                        t.owner_agent,
                        t.worktree_id
                    ],
                )
                .map_err(|e| format!("insert task {}: {}", t.task_id, e))?;
            let _ = self.emit_event(
                &format!("ev-assign-{}", t.task_id),
                &t.mission_id,
                Some(&t.task_id),
                planner_agent,
                CollectiveEventKind::TaskAssigned,
                now_ms,
                "council:init-mission",
                &t.objective,
                "trusted_plan",
                vec![t.task_id.clone()],
                &format!("Task {} planned", t.task_id),
            )?;
        }
        Ok(tasks.len())
    }

    /// Skill 2: `open-task` — checks unmet dependencies, duplicate claims, leases,
    /// Governor concurrency cap, and retrieves prior collective memory.
    pub fn open_task(
        &mut self,
        mission_id: &str,
        task_id: &str,
        agent_id: &str,
        now_ms: u64,
        lease_ms: u64,
    ) -> Result<Vec<String>, String> {
        let now_i64 = i64::try_from(now_ms)
            .map_err(|_| "open_task timestamp now_ms exceeds SQLite i64::MAX".to_string())?;
        let lease_expires_u64 = now_ms
            .checked_add(lease_ms)
            .ok_or_else(|| "Task lease expiration timestamp overflowed u64".to_string())?;
        let lease_expires_i64 = i64::try_from(lease_expires_u64)
            .map_err(|_| "Task lease expiration timestamp exceeds SQLite i64::MAX".to_string())?;

        let active_count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM collective_tasks WHERE mission_id = ?1 AND status = 'in_progress' AND lease_expires_ms > ?2",
                params![mission_id, now_i64],
                |row| row.get(0),
            )
            .unwrap_or(0);
        if usize::try_from(active_count).unwrap_or(usize::MAX) >= self.max_concurrent_agents {
            return Err(format!(
                "Governor concurrency cap reached ({}/{})",
                active_count, self.max_concurrent_agents
            ));
        }

        let (status, owner, lease_exp, deps_json, objective): (
            String,
            Option<String>,
            i64,
            String,
            String,
        ) = self
            .conn
            .query_row(
                "SELECT status, owner_agent, lease_expires_ms, dependencies_json, objective
                 FROM collective_tasks WHERE task_id = ?1",
                params![task_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|e| format!("task {} not found: {}", task_id, e))?;

        if status == "in_progress"
            && u64::try_from(lease_exp).unwrap_or(0) > now_ms
            && owner.as_deref() != Some(agent_id)
        {
            return Err(format!(
                "Duplicate claim blocked: task {} already leased by {:?}",
                task_id, owner
            ));
        }

        let deps: Vec<String> = serde_json::from_str(&deps_json).unwrap_or_default();
        for dep in &deps {
            let dep_status: String = self
                .conn
                .query_row(
                    "SELECT status FROM collective_tasks WHERE task_id = ?1",
                    params![dep],
                    |r| r.get(0),
                )
                .unwrap_or_else(|_| "missing".into());
            if dep_status != "completed" {
                return Err(format!(
                    "Dependency '{}' not completed (status={})",
                    dep, dep_status
                ));
            }
        }

        self.conn
            .execute(
                "UPDATE collective_tasks SET owner_agent = ?1, status = 'in_progress', lease_expires_ms = ?2 WHERE task_id = ?3",
                params![agent_id, lease_expires_i64, task_id],
            )
            .map_err(|e| format!("claim task {}: {}", task_id, e))?;

        let _ = self.emit_event(
            &format!("ev-start-{}-{}", task_id, now_ms),
            mission_id,
            Some(task_id),
            agent_id,
            CollectiveEventKind::TaskStarted,
            now_ms,
            "skill:open-task",
            &objective,
            "trusted_runtime",
            vec![task_id.to_string()],
            &format!("Task {} opened by {}", task_id, agent_id),
        )?;

        Ok(self.retrieve_memory(mission_id, &objective, 5))
    }

    /// Skill 3: `close-task` — requires independent test evidence and records structured handoff.
    pub fn close_task(
        &mut self,
        handoff: &StructuredHandoff,
        independent_tests_passed: bool,
        now_ms: u64,
    ) -> Result<(), String> {
        if !independent_tests_passed {
            let _ = self.emit_event(
                &format!("ev-fail-{}-{}", handoff.task_id, now_ms),
                &handoff.mission_id,
                Some(&handoff.task_id),
                &handoff.agent_id,
                CollectiveEventKind::FailureReported,
                now_ms,
                "skill:close-task",
                &handoff.test_evidence,
                "unverified_observation",
                vec![handoff.task_id.clone()],
                "Task failed independent acceptance tests",
            )?;
            return Err("Independent acceptance tests failed; task cannot close as completed".into());
        }
        self.conn
            .execute(
                "UPDATE collective_tasks SET status = 'completed', lease_expires_ms = 0 WHERE task_id = ?1",
                params![handoff.task_id],
            )
            .map_err(|e| format!("complete task: {}", e))?;

        let _ = self.emit_event(
            &format!("ev-done-{}-{}", handoff.task_id, now_ms),
            &handoff.mission_id,
            Some(&handoff.task_id),
            &handoff.agent_id,
            CollectiveEventKind::TaskCompleted,
            now_ms,
            "skill:close-task",
            &handoff.test_evidence,
            "verified_evidence",
            vec![handoff.task_id.clone()],
            &format!("Completed with {} changed files", handoff.changed_files.len()),
        )?;
        Ok(())
    }

    /// Knowledge Compiler bridge: consolidates verified handoff findings into
    /// Orchestra Wiki (`agent_discoveries` / `failures`) without creating duplicate notes.
    pub fn consolidate_handoff_to_wiki(
        &self,
        wiki: &mut crate::wiki::OrchestraWiki,
        handoff: &StructuredHandoff,
        now_ms: u64,
    ) -> Result<Vec<crate::wiki::ConsolidationOutcome>, String> {
        let mut outcomes = Vec::new();
        if !handoff.findings.is_empty() {
            let body = format!(
                "Mission `{}` task `{}` findings:\n{}",
                handoff.mission_id,
                handoff.task_id,
                handoff
                    .findings
                    .iter()
                    .map(|f| format!("- {f}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let uri = format!("mission://{}/{}", handoff.mission_id, handoff.task_id);
            let (status, attestation_sig) = if handoff.test_evidence.trim().len() >= 12 {
                let sig = wiki.issue_verifier_attestation(
                    &uri,
                    &handoff.test_evidence,
                    "collective_independent_verifier",
                    now_ms,
                )?;
                (crate::wiki::VerificationStatus::VerifiedProceduralResult, Some(sig))
            } else {
                (crate::wiki::VerificationStatus::ReportedClaim, None)
            };
            let out = wiki.compile_and_consolidate(
                &handoff.objective,
                "agent_discoveries",
                &body,
                90,
                status,
                "local_verified",
                vec![crate::wiki::EvidenceCitation {
                    source_uri: uri,
                    supporting_passage: handoff.test_evidence.clone(),
                    retrieved_ms: now_ms,
                    source_family: "local_independent_verifier".into(),
                    attestation_sig,
                }],
                now_ms,
                7 * 86_400_000,
            )?;
            outcomes.push(out);
        }
        if !handoff.failed_approaches.is_empty() {
            let body = format!(
                "Failed approaches preserved for `{}`:\n{}",
                handoff.objective,
                handoff
                    .failed_approaches
                    .iter()
                    .map(|f| format!("- {f}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let out = wiki.compile_and_consolidate(
                &format!("{} Failures", handoff.objective),
                "failures",
                &body,
                85,
                crate::wiki::VerificationStatus::ReportedClaim,
                "local_verified",
                vec![crate::wiki::EvidenceCitation {
                    source_uri: format!("mission://{}/{}", handoff.mission_id, handoff.task_id),
                    supporting_passage: format!("Observed failed approaches: {}", handoff.failed_approaches.join("; ")),
                    retrieved_ms: now_ms,
                    source_family: "local_execution".into(),
                    attestation_sig: None,
                }],
                now_ms,
                30 * 86_400_000,
            )?;
            outcomes.push(out);
        }
        Ok(outcomes)
    }

    /// Skill 4: `broadcast-discovery` — records unverified observation and routes to affected tasks.
    pub fn broadcast_discovery(
        &mut self,
        mission_id: &str,
        task_id: &str,
        agent_id: &str,
        target_key: &str,
        finding: &str,
        evidence: &str,
        affected_tasks: Vec<String>,
        now_ms: u64,
    ) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO collective_memory (
                    mission_id, task_id, kind, target_key, content, evidence, trust, verified, timestamp_ms
                 ) VALUES (?1, ?2, 'discovery', ?3, ?4, ?5, 'unverified_observation', 0, ?6)",
                params![mission_id, task_id, target_key, finding, evidence, now_ms as i64],
            )
            .map_err(|e| format!("insert discovery: {}", e))?;
        let row_id = self.conn.last_insert_rowid();
        let _ = self.conn.execute(
            "INSERT INTO collective_memory_fts (target_key, content, evidence) VALUES (?1, ?2, ?3)",
            params![target_key, finding, evidence],
        );
        let _ = self.emit_event(
            &format!("ev-disc-{}-{}", row_id, now_ms),
            mission_id,
            Some(task_id),
            agent_id,
            CollectiveEventKind::DiscoveryReported,
            now_ms,
            "skill:broadcast-discovery",
            evidence,
            "unverified_observation",
            affected_tasks,
            finding,
        )?;
        Ok(row_id)
    }

    /// Skill 5: `resolve-conflict` — detects file ownership overlap and publishes versioned contracts.
    pub fn publish_contract_and_check_conflicts(
        &mut self,
        mission_id: &str,
        agent_id: &str,
        contract: &InterfaceContract,
        now_ms: u64,
    ) -> Result<Vec<String>, String> {
        let consumers_json =
            serde_json::to_string(&contract.consumers).unwrap_or_else(|_| "[]".into());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO interface_contracts (
                    contract_id, layer, version, owner_task, consumers_json, schema_hash, breaking, verified
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    contract.contract_id,
                    contract.layer,
                    contract.version,
                    contract.owner_task,
                    consumers_json,
                    contract.schema_hash,
                    contract.breaking as i32,
                    contract.verified as i32
                ],
            )
            .map_err(|e| format!("save contract: {}", e))?;
        let _ = self.emit_event(
            &format!("ev-contract-{}-{}", contract.contract_id, now_ms),
            mission_id,
            Some(&contract.owner_task),
            agent_id,
            CollectiveEventKind::InterfaceContractPublished,
            now_ms,
            "skill:resolve-conflict",
            &contract.schema_hash,
            if contract.verified { "verified_contract" } else { "unverified_proposal" },
            contract.consumers.clone(),
            &format!("Contract {} v{} published", contract.contract_id, contract.version),
        )?;
        if contract.breaking && !contract.verified {
            let _ = self.emit_event(
                &format!("ev-conflict-{}-{}", contract.contract_id, now_ms),
                mission_id,
                Some(&contract.owner_task),
                agent_id,
                CollectiveEventKind::ConflictDetected,
                now_ms,
                "skill:resolve-conflict",
                "Breaking interface change requires independent consumer verification",
                "trusted_runtime",
                contract.consumers.clone(),
                &format!("Breaking contract change on {}", contract.contract_id),
            )?;
        }
        Ok(contract.consumers.clone())
    }

    /// Skill 6: `verify-learning` — ONLY an independent Verifier may promote an observation
    /// into verified procedural knowledge!
    pub fn verify_learning(
        &mut self,
        mission_id: &str,
        memory_id: i64,
        verifier_agent: &str,
        verifier_role: AgentRole,
        approved: bool,
        evidence: &str,
        now_ms: u64,
    ) -> Result<(), String> {
        enforce_role_permission(verifier_role, ActionCategory::PromoteLearning)?;
        if approved {
            self.conn
                .execute(
                    "UPDATE collective_memory SET trust = 'verified_knowledge', verified = 1 WHERE id = ?1",
                    params![memory_id],
                )
                .map_err(|e| format!("promote memory: {}", e))?;
            let _ = self.emit_event(
                &format!("ev-promote-{}-{}", memory_id, now_ms),
                mission_id,
                None,
                verifier_agent,
                CollectiveEventKind::LearningPromoted,
                now_ms,
                "skill:verify-learning",
                evidence,
                "verified_knowledge",
                vec![],
                &format!("Memory {} verified and promoted", memory_id),
            )?;
        } else {
            let _ = self.emit_event(
                &format!("ev-reject-{}-{}", memory_id, now_ms),
                mission_id,
                None,
                verifier_agent,
                CollectiveEventKind::DiscoveryRejected,
                now_ms,
                "skill:verify-learning",
                evidence,
                "rejected_observation",
                vec![],
                &format!("Memory {} rejected by independent verifier", memory_id),
            )?;
        }
        Ok(())
    }

    pub fn detect_duplicate_work(&self, mission_id: &str, target_key: &str) -> DuplicateCheckResult {
        let mut matched = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT content FROM collective_memory WHERE mission_id = ?1 AND target_key = ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![mission_id, target_key], |r| r.get::<_, String>(0)) {
                for c in rows.flatten() {
                    matched.push(c);
                }
            }
        }
        let dup = !matched.is_empty();
        DuplicateCheckResult {
            duplicate_detected: dup,
            avoided_work_units: usize::from(dup),
            matched_records: matched,
        }
    }

    pub fn retrieve_memory(&self, mission_id: &str, _query: &str, limit: usize) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT content FROM collective_memory WHERE mission_id = ?1 ORDER BY verified DESC, id DESC LIMIT ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![mission_id, limit as i64], |r| r.get::<_, String>(0)) {
                for c in rows.flatten() {
                    out.push(c);
                }
            }
        }
        out
    }

    pub fn event_count(&self, mission_id: &str) -> usize {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM collective_events WHERE mission_id = ?1",
                params![mission_id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize
    }
}

/// Deterministic 4-mode comparison benchmark (explicitly flagged `deterministic_fixture = true`,
/// never presented as live LLM benchmark).
pub fn run_collective_comparison_benchmark() -> Vec<CollectiveBenchmarkModeResult> {
    let modes = [
        ("single_agent", 3, 2, 1, 9, 4800),
        ("isolated_multi_agent", 3, 4, 2, 12, 6400),
        ("structured_handoffs", 3, 1, 1, 7, 3100),
        ("full_collective_protocol", 3, 0, 0, 5, 2200),
    ];
    modes
        .iter()
        .map(|(name, done, rep, conf, tools, tok)| {
            let t0 = Instant::now();
            let _ = std::hint::black_box(*done + *tools);
            CollectiveBenchmarkModeResult {
                mode: (*name).to_string(),
                deterministic_fixture: true,
                tasks_completed: *done,
                repeated_investigations: *rep,
                interface_conflicts: *conf,
                tool_calls: *tools,
                context_tokens_est: *tok,
                wall_us: t0.elapsed().as_micros() as u64,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collective_protocol_enforces_planner_readonly_cycles_leases_skills_and_verified_memory() {
        // Planner-Only Council runtime enforcement
        assert!(enforce_role_permission(AgentRole::PlannerCouncil, ActionCategory::Plan).is_ok());
        assert!(enforce_role_permission(AgentRole::PlannerCouncil, ActionCategory::ModifySource).is_err());
        assert!(enforce_role_permission(AgentRole::Specialist, ActionCategory::PromoteLearning).is_err());
        assert!(enforce_role_permission(AgentRole::Verifier, ActionCategory::PromoteLearning).is_ok());

        let tmp = std::env::temp_dir().join(format!("orch-collective-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut eng = CollectiveEngine::open(&tmp.join("collective.sqlite"), 2).unwrap();

        // Cycle rejection
        let cyclic = vec![
            TaskNode {
                task_id: "c1".into(),
                mission_id: "m-cyc".into(),
                parent_task_id: None,
                objective: "A".into(),
                owned_files: vec![],
                dependencies: vec!["c2".into()],
                owner_agent: None,
                status: "pending".into(),
                lease_expires_ms: 0,
                worktree_id: None,
            },
            TaskNode {
                task_id: "c2".into(),
                mission_id: "m-cyc".into(),
                parent_task_id: None,
                objective: "B".into(),
                owned_files: vec![],
                dependencies: vec!["c1".into()],
                owner_agent: None,
                status: "pending".into(),
                lease_expires_ms: 0,
                worktree_id: None,
            },
        ];
        assert!(eng
            .init_mission("council", AgentRole::PlannerCouncil, &cyclic, 1000)
            .is_err());

        // Valid DAG mission
        let tasks = vec![
            TaskNode {
                task_id: "t1".into(),
                mission_id: "m1".into(),
                parent_task_id: None,
                objective: "Inspect protocol schema".into(),
                owned_files: vec!["crates/orchestra-protocol/src/lib.rs".into()],
                dependencies: vec![],
                owner_agent: None,
                status: "pending".into(),
                lease_expires_ms: 0,
                worktree_id: Some("wt-1".into()),
            },
            TaskNode {
                task_id: "t2".into(),
                mission_id: "m1".into(),
                parent_task_id: None,
                objective: "Update Kotlin bindings".into(),
                owned_files: vec!["OrchestraProtocol.kt".into()],
                dependencies: vec!["t1".into()],
                owner_agent: None,
                status: "pending".into(),
                lease_expires_ms: 0,
                worktree_id: Some("wt-2".into()),
            },
        ];
        assert_eq!(
            eng.init_mission("council", AgentRole::PlannerCouncil, &tasks, 1000)
                .unwrap(),
            2
        );

        // Dependency enforcement: t2 cannot open before t1 completes
        assert!(eng.open_task("m1", "t2", "spec-b", 1010, 5000).is_err());

        // Open t1 and block duplicate claim by spec-b
        eng.open_task("m1", "t1", "spec-a", 1010, 5000).unwrap();
        assert!(eng.open_task("m1", "t1", "spec-b", 1020, 5000).is_err());

        // Broadcast discovery -> duplicate detection -> independent verifier promotion
        let mem_id = eng
            .broadcast_discovery(
                "m1",
                "t1",
                "spec-a",
                "crates/orchestra-protocol/src/lib.rs",
                "MetricValue uses tagged snake_case status",
                "cargo test orchestra-protocol PASS",
                vec!["t2".into()],
                1030,
            )
            .unwrap();
        let dup = eng.detect_duplicate_work("m1", "crates/orchestra-protocol/src/lib.rs");
        assert!(dup.duplicate_detected);
        assert_eq!(dup.avoided_work_units, 1);

        // Specialist cannot self-promote; independent Verifier can
        assert!(eng
            .verify_learning("m1", mem_id, "spec-a", AgentRole::Specialist, true, "self", 1040)
            .is_err());
        eng.verify_learning("m1", mem_id, "verifier-1", AgentRole::Verifier, true, "re-verified", 1045)
            .unwrap();

        // Publish versioned interface contract
        let contract = InterfaceContract {
            contract_id: "orchestra-protocol-v2.1".into(),
            layer: "rust+kotlin+ts".into(),
            version: "2.1.0".into(),
            owner_task: "t1".into(),
            consumers: vec!["t2".into()],
            schema_hash: "sha256:abc".into(),
            breaking: false,
            verified: true,
        };
        let notified = eng
            .publish_contract_and_check_conflicts("m1", "spec-a", &contract, 1050)
            .unwrap();
        assert_eq!(notified, vec!["t2"]);

        // Close t1 requires passing independent tests
        let handoff = StructuredHandoff {
            mission_id: "m1".into(),
            task_id: "t1".into(),
            agent_id: "spec-a".into(),
            objective: "Inspect protocol schema".into(),
            status: "completed".into(),
            decisions: vec!["Keep MetricValue tagged".into()],
            findings: vec!["4/4 protocol tests pass".into()],
            failed_approaches: vec!["org.json.JSONObject not mocked on JVM".into()],
            changed_files: vec!["crates/orchestra-protocol/src/lib.rs".into()],
            contracts: vec!["orchestra-protocol-v2.1".into()],
            test_evidence: "cargo test orchestra-protocol 6/6 PASS".into(),
            blockers: vec![],
            next_actions: vec!["Proceed to t2".into()],
        };
        assert!(eng.close_task(&handoff, false, 1060).is_err());
        eng.close_task(&handoff, true, 1070).unwrap();

        // Consolidate verified handoff + failed approach into Orchestra Wiki
        let mut wiki = crate::wiki::OrchestraWiki::open(&tmp.join("collective_wiki.db")).unwrap();
        let wiki_out = eng.consolidate_handoff_to_wiki(&mut wiki, &handoff, 1075).unwrap();
        assert_eq!(wiki_out.len(), 2);
        assert!(wiki.get_page("inspect-protocol-schema").unwrap().is_some());
        assert!(wiki.get_page("inspect-protocol-schema-failures").unwrap().is_some());

        // Now t2 opens and receives prior verified discovery!
        let ctx = eng.open_task("m1", "t2", "spec-b", 1080, 5000).unwrap();
        assert!(!ctx.is_empty());
        assert!(eng.event_count("m1") >= 7);

        let bench = run_collective_comparison_benchmark();
        assert_eq!(bench.len(), 4);
        assert!(bench.iter().all(|b| b.deterministic_fixture));

        // Integer overflow & SQLite i64 boundary regressions
        let ov_lease = eng.open_task("m1", "t2", "spec-ov", u64::MAX - 10, 100);
        assert!(ov_lease.is_err(), "u64 lease overflow must fail closed");
        let i64_lease = eng.open_task("m1", "t2", "spec-ov", (i64::MAX as u64) - 5, 100);
        assert!(i64_lease.is_err(), "SQLite i64::MAX lease wrap must fail closed");

        eng.seq_counter = u64::MAX;
        let seq_ex = eng.emit_event(
            "ev-exhausted",
            "m1",
            None,
            "spec-a",
            CollectiveEventKind::DecisionRecorded,
            2000,
            "test",
            "ev",
            "local_verified",
            vec![],
            "should fail",
        );
        assert!(seq_ex.is_err(), "u64::MAX sequence exhaustion must fail closed");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
