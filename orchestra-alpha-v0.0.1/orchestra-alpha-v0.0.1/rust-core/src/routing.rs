//! Mission F (Phase 8): Intelligent Specialist Routing, Dynamic DAG Generation,
//! and Adaptive Reasoning/Output Budgeting.
//!
//! Preserves the First Ideology: agents are not models. Multiple selected specialist
//! roles share one loaded inference model rather than loading one model per role.
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskDifficulty {
    Trivial,
    Moderate,
    Complex,
    HighRisk,
}

impl TaskDifficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trivial => "trivial",
            Self::Moderate => "moderate",
            Self::Complex => "complex",
            Self::HighRisk => "high-risk",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DynamicNode {
    pub role: &'static str,
    pub deps: Vec<&'static str>,
    pub output_budget_tokens: u64,
    pub reasoning_budget_tokens: Option<u64>,
    pub verifier: bool,
}

#[derive(Clone, Debug)]
pub struct DynamicPlan {
    pub difficulty: TaskDifficulty,
    pub domains: Vec<&'static str>,
    pub shared_model_strategy: &'static str,
    pub nodes: Vec<DynamicNode>,
    pub early_exit_allowed: bool,
}

impl DynamicPlan {
    pub fn to_json(&self) -> Value {
        json!({
            "difficulty": self.difficulty.as_str(),
            "domains": self.domains,
            "shared_model_strategy": self.shared_model_strategy,
            "selected_specialist_count": self.nodes.len(),
            "fixed_dag_specialist_count": 10,
            "estimated_call_savings_pct": ((10usize.saturating_sub(self.nodes.len())) * 100) / 10,
            "early_exit_allowed": self.early_exit_allowed,
            "nodes": self.nodes.iter().map(|n| json!({
                "role": n.role,
                "deps": n.deps,
                "output_budget_tokens": n.output_budget_tokens,
                "reasoning_budget_tokens": n.reasoning_budget_tokens,
                "verifier": n.verifier
            })).collect::<Vec<_>>()
        })
    }
}

pub fn classify_and_plan(
    task: &str,
    base_output: u64,
    supports_reasoning_budget: bool,
) -> DynamicPlan {
    let low = task.to_lowercase();
    let mut domains: Vec<&'static str> = Vec::new();
    let has_security = low.contains("security")
        || low.contains("vuln")
        || low.contains("sandbox")
        || low.contains("auth")
        || low.contains("cve")
        || low.contains("audit");
    let has_backend = low.contains("api")
        || low.contains("http")
        || low.contains("rust")
        || low.contains("server")
        || low.contains("backend")
        || low.contains("concurrency");
    let has_frontend = low.contains("ui")
        || low.contains("desktop")
        || low.contains("dashboard")
        || low.contains("frontend")
        || low.contains("egui");
    let has_db = low.contains("sql")
        || low.contains("sqlite")
        || low.contains("database")
        || low.contains("schema")
        || low.contains("checkpoint");
    let has_perf = low.contains("perf")
        || low.contains("latency")
        || low.contains("vram")
        || low.contains("memory")
        || low.contains("benchmark")
        || low.contains("optimiz");
    let has_debug = low.contains("bug")
        || low.contains("fix")
        || low.contains("crash")
        || low.contains("panic")
        || low.contains("deadlock")
        || low.contains("fail");
    let has_docs = low.contains("doc") || low.contains("readme") || low.contains("guide");
    let has_arch = low.contains("architect")
        || low.contains("redesign")
        || low.contains("refactor")
        || low.contains("migration");

    if has_security {
        domains.push("security");
    }
    if has_backend {
        domains.push("backend");
    }
    if has_frontend {
        domains.push("frontend");
    }
    if has_db {
        domains.push("database");
    }
    if has_perf {
        domains.push("performance");
    }
    if has_debug {
        domains.push("debugging");
    }
    if has_docs {
        domains.push("documentation");
    }
    if has_arch {
        domains.push("architecture");
    }
    if domains.is_empty() {
        domains.push("general");
    }

    let word_count = task.split_whitespace().count();
    let difficulty = if has_security || (domains.len() >= 3 && has_arch) {
        TaskDifficulty::HighRisk
    } else if domains.len() >= 2 || word_count >= 24 || has_arch {
        TaskDifficulty::Complex
    } else if word_count <= 8 && !has_debug && !has_perf {
        TaskDifficulty::Trivial
    } else {
        TaskDifficulty::Moderate
    };

    let (out_budget, reason_budget) = match difficulty {
        TaskDifficulty::Trivial => (
            (base_output / 2).max(128),
            if supports_reasoning_budget {
                Some(128)
            } else {
                None
            },
        ),
        TaskDifficulty::Moderate => (
            base_output.max(256),
            if supports_reasoning_budget {
                Some(256)
            } else {
                None
            },
        ),
        TaskDifficulty::Complex => (
            base_output.saturating_mul(2).min(4096),
            if supports_reasoning_budget {
                Some(512)
            } else {
                None
            },
        ),
        TaskDifficulty::HighRisk => (
            base_output.saturating_mul(2).min(4096),
            if supports_reasoning_budget {
                Some(768)
            } else {
                None
            },
        ),
    };

    let mut nodes: Vec<DynamicNode> = Vec::new();
    let add_node = |list: &mut Vec<DynamicNode>,
                    role: &'static str,
                    deps: Vec<&'static str>,
                    verifier: bool| {
        if !list.iter().any(|n| n.role == role) {
            list.push(DynamicNode {
                role,
                deps,
                output_budget_tokens: out_budget,
                reasoning_budget_tokens: reason_budget,
                verifier,
            });
        }
    };

    if difficulty == TaskDifficulty::Trivial {
        let primary = if has_docs {
            "docs"
        } else if has_frontend {
            "frontend"
        } else if has_db {
            "database"
        } else if has_backend {
            "backend"
        } else {
            "researcher"
        };
        add_node(&mut nodes, primary, vec![], false);
    } else {
        // Planner/architect root only for complex/high-risk tasks
        let mut root_deps: Vec<&'static str> = Vec::new();
        if matches!(
            difficulty,
            TaskDifficulty::Complex | TaskDifficulty::HighRisk
        ) {
            add_node(&mut nodes, "architect", vec![], false);
            root_deps.push("architect");
        }
        let mut workers: Vec<&'static str> = Vec::new();
        if has_debug {
            add_node(&mut nodes, "debugger", root_deps.clone(), false);
            workers.push("debugger");
        }
        if has_backend {
            add_node(&mut nodes, "backend", root_deps.clone(), false);
            workers.push("backend");
        }
        if has_frontend {
            add_node(&mut nodes, "frontend", root_deps.clone(), false);
            workers.push("frontend");
        }
        if has_db {
            add_node(&mut nodes, "database", root_deps.clone(), false);
            workers.push("database");
        }
        if has_perf {
            add_node(&mut nodes, "performance", root_deps.clone(), false);
            workers.push("performance");
        }
        if has_docs {
            add_node(&mut nodes, "docs", root_deps.clone(), false);
            workers.push("docs");
        }
        if workers.is_empty() {
            add_node(&mut nodes, "backend", root_deps.clone(), false);
            workers.push("backend");
        }
        if matches!(
            difficulty,
            TaskDifficulty::Complex | TaskDifficulty::HighRisk
        ) {
            add_node(&mut nodes, "tester", workers.clone(), true);
            add_node(&mut nodes, "reviewer", vec!["tester"], true);
        } else {
            add_node(&mut nodes, "reviewer", workers.clone(), true);
        }
        if has_security {
            let sec_dep = if nodes.iter().any(|n| n.role == "reviewer") {
                vec!["reviewer"]
            } else {
                workers
            };
            add_node(&mut nodes, "security-auditor", sec_dep, true);
        }
    }

    DynamicPlan {
        difficulty,
        domains,
        shared_model_strategy: "single-shared-model-first-ideology",
        early_exit_allowed: difficulty == TaskDifficulty::Trivial,
        nodes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trivial_task_selects_single_specialist_and_small_budget() {
        let p = classify_and_plan("Update README typo", 512, true);
        assert_eq!(p.difficulty, TaskDifficulty::Trivial);
        assert_eq!(p.nodes.len(), 1);
        assert_eq!(p.nodes[0].role, "docs");
        assert_eq!(p.nodes[0].output_budget_tokens, 256);
        assert_eq!(p.nodes[0].reasoning_budget_tokens, Some(128));
    }

    #[test]
    fn high_risk_security_backend_task_adds_verifiers_and_auditor() {
        let p = classify_and_plan(
            "Audit HTTP security sandbox and SQLite checkpoint concurrency for race conditions",
            512,
            false,
        );
        assert_eq!(p.difficulty, TaskDifficulty::HighRisk);
        assert!(p.nodes.iter().any(|n| n.role == "architect"));
        assert!(p.nodes.iter().any(|n| n.role == "backend"));
        assert!(p.nodes.iter().any(|n| n.role == "database"));
        assert!(p.nodes.iter().any(|n| n.role == "security-auditor"));
        assert!(p.nodes.iter().all(|n| n.reasoning_budget_tokens.is_none()));
    }
}
