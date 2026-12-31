// SPDX-License-Identifier: Apache-2.0
//! Reusable Orchestra Graph Engine & n8n-inspired Visual Workflow Studio core.
//!
//! Zero extra dependencies. Shared across Automation, Atlas knowledge graphs,
//! Agent relationships, Execution timelines, AIE memory graphs, and Security
//! boundary visualization.
//!
//! Safety guarantees:
//! - Imported workflows never automatically receive permissions (`permissions_granted: false`).
//! - Typed port validation + Kahn's-algorithm cycle detection reject invalid DAGs.
//! - Rejects secret/credential patterns in node labels and configs.
//! - Bounded graph size (`<= 2000` core / `<= 100` UI), bounded concurrency (`<= 4`),
//!   deadline enforcement (`--deadline-ms`), approval token gating (`--approval-token`),
//!   and cooperative `AtomicBool` cancellation.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const WORKFLOW_SCHEMA_VERSION: &str = "orchestra-workflow/2.1";
pub const MAX_UI_GRAPH_NODES: usize = 100;
pub const MAX_GRAPH_NODES: usize = 2_000;
pub const MAX_GRAPH_EDGES: usize = 8_000;
pub const MAX_CONCURRENCY: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphKind {
    AtlasKnowledge,
    AgentRelationships,
    ExecutionTimeline,
    AieMemory,
    SoftwareArchitecture,
    SecurityBoundaries,
    WorkflowAutomation,
}

impl GraphKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AtlasKnowledge => "atlas_knowledge",
            Self::AgentRelationships => "agent_relationships",
            Self::ExecutionTimeline => "execution_timeline",
            Self::AieMemory => "aie_memory",
            Self::SoftwareArchitecture => "software_architecture",
            Self::SecurityBoundaries => "security_boundaries",
            Self::WorkflowAutomation => "workflow_automation",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeCategory {
    Trigger,
    Intelligence,
    Memory,
    Logic,
    Security,
    Tool,
    Output,
}

impl NodeCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trigger => "trigger",
            Self::Intelligence => "intelligence",
            Self::Memory => "memory",
            Self::Logic => "logic",
            Self::Security => "security",
            Self::Tool => "tool",
            Self::Output => "output",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortType {
    Trigger,
    Text,
    Json,
    Bool,
    Number,
    Any,
}

impl PortType {
    pub fn compatible_with(self, target: Self) -> bool {
        self == Self::Any || target == Self::Any || self == target
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeExecState {
    Idle,
    Queued,
    Running,
    WaitingForApproval,
    Completed,
    Failed,
    Cancelled,
    Skipped,
}

impl NodeExecState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Queued => "queued",
            Self::Running => "running",
            Self::WaitingForApproval => "waiting_for_approval",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorkflowNode {
    pub id: String,
    pub label: String,
    pub node_type: String,
    pub category: NodeCategory,
    pub x: f32,
    pub y: f32,
    pub input_port: Option<PortType>,
    pub output_port: Option<PortType>,
    pub enabled: bool,
    pub requires_approval: bool,
    pub config: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct WorkflowEdge {
    pub id: String,
    pub from_node: String,
    pub to_node: String,
    pub label: Option<String>,
    pub conditional_branch: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct WorkflowGraph {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub kind: GraphKind,
    pub permissions_granted: bool,
    pub nodes: Vec<WorkflowNode>,
    pub edges: Vec<WorkflowEdge>,
}

#[derive(Clone, Debug)]
pub struct WorkflowExecOptions {
    pub deadline_ms: Option<u64>,
    pub approval_token: Option<String>,
    pub max_concurrency: usize,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for WorkflowExecOptions {
    fn default() -> Self {
        Self {
            deadline_ms: None,
            approval_token: None,
            max_concurrency: MAX_CONCURRENCY,
            cancel: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct NodeExecRecord {
    pub node_id: String,
    pub state: NodeExecState,
    pub elapsed_us: u128,
    pub output_preview: String,
    pub error: Option<String>,
}

impl NodeExecRecord {
    pub fn to_json(&self) -> Value {
        json!({
            "node_id": self.node_id,
            "state": self.state.as_str(),
            "elapsed_us": self.elapsed_us,
            "output_preview": self.output_preview,
            "error": self.error,
        })
    }
}

#[derive(Clone, Debug)]
pub struct WorkflowRunReport {
    pub workflow_id: String,
    pub valid: bool,
    pub ok: bool,
    pub cancelled: bool,
    pub timed_out: bool,
    pub max_concurrency: usize,
    pub ai_tokens_used: u64,
    pub records: Vec<NodeExecRecord>,
    pub errors: Vec<String>,
}

impl WorkflowRunReport {
    pub fn to_json(&self) -> Value {
        json!({
            "workflow_id": self.workflow_id,
            "valid": self.valid,
            "ok": self.ok,
            "cancelled": self.cancelled,
            "timed_out": self.timed_out,
            "max_concurrency": self.max_concurrency,
            "ai_tokens_used": self.ai_tokens_used,
            "records": self.records.iter().map(|r| r.to_json()).collect::<Vec<_>>(),
            "errors": self.errors,
        })
    }
}

fn contains_secret_marker(s: &str) -> bool {
    let low = s.to_ascii_lowercase();
    [
        "ghp_",
        "gho_",
        "github_pat_",
        "sk-",
        "begin private key",
        "begin rsa private key",
        "api_key=",
        "password=",
        "secret=",
        "bearer ",
    ]
    .iter()
    .any(|p| low.contains(p))
}

fn parse_category(s: &str) -> NodeCategory {
    match s {
        "trigger" => NodeCategory::Trigger,
        "intelligence" => NodeCategory::Intelligence,
        "memory" => NodeCategory::Memory,
        "logic" => NodeCategory::Logic,
        "security" => NodeCategory::Security,
        "tool" => NodeCategory::Tool,
        _ => NodeCategory::Output,
    }
}

fn port_to_str(p: PortType) -> &'static str {
    match p {
        PortType::Trigger => "trigger",
        PortType::Text => "text",
        PortType::Json => "json",
        PortType::Bool => "bool",
        PortType::Number => "number",
        PortType::Any => "any",
    }
}

fn parse_port(s: &str) -> Option<PortType> {
    match s.trim().to_ascii_lowercase().as_str() {
        "trigger" => Some(PortType::Trigger),
        "text" => Some(PortType::Text),
        "json" => Some(PortType::Json),
        "bool" => Some(PortType::Bool),
        "number" => Some(PortType::Number),
        "any" => Some(PortType::Any),
        _ => None,
    }
}

fn is_valid_approval_token(token: &str) -> bool {
    let trimmed = token.trim();
    trimmed.len() >= 8
        && trimmed.len() <= 256
        && !trimmed.chars().any(char::is_whitespace)
        && !contains_secret_marker(trimmed)
}

impl WorkflowGraph {
    pub fn to_json(&self) -> Value {
        json!({
            "schema": self.schema,
            "id": self.id,
            "name": self.name,
            "kind": self.kind.as_str(),
            "permissions_granted": false,
            "nodes": self.nodes.iter().map(|n| json!({
                "id": n.id,
                "label": n.label,
                "node_type": n.node_type,
                "category": n.category.as_str(),
                "x": n.x,
                "y": n.y,
                "input_port": n.input_port.map(port_to_str),
                "output_port": n.output_port.map(port_to_str),
                "enabled": n.enabled,
                "requires_approval": n.requires_approval,
                "config": n.config,
            })).collect::<Vec<_>>(),
            "edges": self.edges.iter().map(|e| json!({
                "id": e.id,
                "from_node": e.from_node,
                "to_node": e.to_node,
                "label": e.label,
                "conditional_branch": e.conditional_branch,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Parse a versioned workflow JSON document. Always resets `permissions_granted`
/// to `false` so imported workflows never receive automatic permissions.
pub fn parse_workflow_json(raw: &str) -> Result<WorkflowGraph, String> {
    if raw.len() > 2 * 1024 * 1024 {
        return Err("workflow JSON exceeds 2 MiB safety limit".into());
    }
    let val: Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid workflow JSON: {e}"))?;
    let schema = val["schema"].as_str().unwrap_or("");
    if schema != WORKFLOW_SCHEMA_VERSION {
        return Err(format!(
            "unsupported workflow schema '{schema}' (expected '{WORKFLOW_SCHEMA_VERSION}')"
        ));
    }
    let nodes_arr = val["nodes"]
        .as_array()
        .ok_or_else(|| "workflow JSON missing 'nodes' array".to_string())?;
    let edges_arr = val["edges"]
        .as_array()
        .ok_or_else(|| "workflow JSON missing 'edges' array".to_string())?;
    if nodes_arr.len() > MAX_GRAPH_NODES {
        return Err(format!("node count exceeds limit {MAX_GRAPH_NODES}"));
    }
    if edges_arr.len() > MAX_GRAPH_EDGES {
        return Err(format!("edge count exceeds limit {MAX_GRAPH_EDGES}"));
    }

    let mut nodes = Vec::with_capacity(nodes_arr.len());
    for nv in nodes_arr {
        let id = nv["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "workflow node missing id".to_string())?
            .to_string();
        let node_type = nv["node_type"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("node '{id}' missing node_type"))?
            .to_string();
        let mut cfg = BTreeMap::new();
        if let Some(obj) = nv["config"].as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    cfg.insert(k.clone(), s.to_string());
                } else if let Some(b) = v.as_bool() {
                    cfg.insert(k.clone(), b.to_string());
                } else if let Some(num) = v.as_f64() {
                    cfg.insert(k.clone(), num.to_string());
                }
            }
        }
        let input_port = match nv["input_port"].as_str() {
            Some(raw_port) => Some(
                parse_port(raw_port)
                    .ok_or_else(|| format!("node '{id}' has unknown input_port '{raw_port}'"))?,
            ),
            None => None,
        };
        let output_port = match nv["output_port"].as_str() {
            Some(raw_port) => Some(
                parse_port(raw_port)
                    .ok_or_else(|| format!("node '{id}' has unknown output_port '{raw_port}'"))?,
            ),
            None => None,
        };
        nodes.push(WorkflowNode {
            id,
            label: nv["label"].as_str().unwrap_or("Node").to_string(),
            node_type,
            category: parse_category(nv["category"].as_str().unwrap_or("output")),
            x: nv["x"].as_f64().unwrap_or(0.0) as f32,
            y: nv["y"].as_f64().unwrap_or(0.0) as f32,
            input_port,
            output_port,
            enabled: nv["enabled"].as_bool().unwrap_or(true),
            requires_approval: nv["requires_approval"].as_bool().unwrap_or(false),
            config: cfg,
        });
    }

    let mut edges = Vec::with_capacity(edges_arr.len());
    for (idx, ev) in edges_arr.iter().enumerate() {
        let from_node = ev["from_node"]
            .as_str()
            .ok_or_else(|| "edge missing from_node".to_string())?
            .to_string();
        let to_node = ev["to_node"]
            .as_str()
            .ok_or_else(|| "edge missing to_node".to_string())?
            .to_string();
        edges.push(WorkflowEdge {
            id: ev["id"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("e-{idx}")),
            from_node,
            to_node,
            label: ev["label"].as_str().map(str::to_string),
            conditional_branch: ev["conditional_branch"].as_bool(),
        });
    }

    Ok(WorkflowGraph {
        schema: WORKFLOW_SCHEMA_VERSION.into(),
        id: val["id"].as_str().unwrap_or("custom-workflow").to_string(),
        name: val["name"]
            .as_str()
            .unwrap_or("Custom Workflow")
            .to_string(),
        kind: GraphKind::WorkflowAutomation,
        // Never trust permissions_granted from imported JSON.
        permissions_granted: false,
        nodes,
        edges,
    })
}

/// Validate graph size limits, unique IDs, port compatibility, secret hygiene,
/// and DAG acyclicity (Kahn's algorithm). Returns both flat topological order and
/// dependency-level layers for bounded concurrent execution.
/// Flat topological order plus dependency layers for bounded parallel execution.
pub type WorkflowLayers = (Vec<String>, Vec<Vec<String>>);

pub fn validate_and_sort_layers(wf: &WorkflowGraph) -> Result<WorkflowLayers, Vec<String>> {
    let mut errors = Vec::new();
    if wf.nodes.len() > MAX_GRAPH_NODES {
        errors.push(format!("node count exceeds limit {MAX_GRAPH_NODES}"));
        return Err(errors);
    }
    if wf.edges.len() > MAX_GRAPH_EDGES {
        errors.push(format!("edge count exceeds limit {MAX_GRAPH_EDGES}"));
        return Err(errors);
    }

    let mut node_map: BTreeMap<&str, &WorkflowNode> = BTreeMap::new();
    for n in &wf.nodes {
        if node_map.insert(n.id.as_str(), n).is_some() {
            errors.push(format!("duplicate node id '{}'", n.id));
        }
        if contains_secret_marker(&n.label) || n.config.values().any(|v| contains_secret_marker(v))
        {
            errors.push(format!("node '{}' contains forbidden secret pattern", n.id));
        }
    }

    let mut in_deg: BTreeMap<&str, usize> = wf.nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut seen_edges: BTreeSet<&str> = BTreeSet::new();

    for e in &wf.edges {
        if !seen_edges.insert(e.id.as_str()) {
            errors.push(format!("duplicate edge id '{}'", e.id));
        }
        if e.from_node == e.to_node {
            errors.push(format!("self-loop on node '{}' is forbidden", e.from_node));
            continue;
        }
        let Some(src) = node_map.get(e.from_node.as_str()) else {
            errors.push(format!(
                "edge '{}' references unknown source '{}'",
                e.id, e.from_node
            ));
            continue;
        };
        let Some(dst) = node_map.get(e.to_node.as_str()) else {
            errors.push(format!(
                "edge '{}' references unknown target '{}'",
                e.id, e.to_node
            ));
            continue;
        };
        match (src.output_port, dst.input_port) {
            (Some(out_p), Some(in_p)) if !out_p.compatible_with(in_p) => {
                errors.push(format!(
                    "incompatible ports on edge '{}': {} -> {}",
                    e.id,
                    port_to_str(out_p),
                    port_to_str(in_p)
                ));
            }
            (None, _) => errors.push(format!("source node '{}' has no output port", src.id)),
            (_, None) => errors.push(format!("target node '{}' has no input port", dst.id)),
            _ => {}
        }
        adj.entry(e.from_node.as_str())
            .or_default()
            .push(e.to_node.as_str());
        let entry = in_deg.entry(e.to_node.as_str()).or_insert(0usize);
        *entry = entry.saturating_add(1);
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut q: VecDeque<&str> = in_deg
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(&id, _)| id)
        .collect();
    let mut order = Vec::with_capacity(wf.nodes.len());
    let mut layers = Vec::new();
    while !q.is_empty() {
        let wave_len = q.len();
        let mut layer = Vec::with_capacity(wave_len);
        for _ in 0..wave_len {
            let Some(u) = q.pop_front() else {
                break;
            };
            order.push(u.to_string());
            layer.push(u.to_string());
            if let Some(nexts) = adj.get(u) {
                for &v in nexts {
                    if let Some(d) = in_deg.get_mut(v) {
                        *d = d.saturating_sub(1);
                        if *d == 0 {
                            q.push_back(v);
                        }
                    }
                }
            }
        }
        layers.push(layer);
    }

    if order.len() != wf.nodes.len() {
        errors.push("workflow contains a cycle (unbounded loops are forbidden)".into());
        return Err(errors);
    }
    Ok((order, layers))
}

/// Validate graph size limits, unique IDs, port compatibility, secret hygiene,
/// and DAG acyclicity (Kahn's algorithm). Returns topological order when valid.
pub fn validate_and_sort_workflow(wf: &WorkflowGraph) -> Result<Vec<String>, Vec<String>> {
    validate_and_sort_layers(wf).map(|(order, _)| order)
}

fn execute_single_node(
    node: &WorkflowNode,
    incoming: &[String],
    run_start: Instant,
    deadline_ms: Option<u64>,
    cancel: Option<&Arc<AtomicBool>>,
) -> (NodeExecState, String, Option<String>) {
    if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
        return (
            NodeExecState::Cancelled,
            String::new(),
            Some("cancelled by cooperative signal".into()),
        );
    }
    if let Some(limit_ms) = deadline_ms {
        if run_start.elapsed().as_millis() >= limit_ms as u128 {
            return (
                NodeExecState::Failed,
                String::new(),
                Some(format!("workflow deadline ({limit_ms}ms) exceeded")),
            );
        }
    }

    match node.node_type.as_str() {
        "manual_trigger" | "event_trigger" | "cron_trigger" => {
            let seed = node
                .config
                .get("payload")
                .cloned()
                .unwrap_or_else(|| "start".into());
            (NodeExecState::Completed, seed, None)
        }
        "transform_upper" => {
            let input = incoming.join(" ");
            (NodeExecState::Completed, input.to_ascii_uppercase(), None)
        }
        "transform_count_chars" => {
            let total: usize = incoming.iter().map(|s| s.chars().count()).sum();
            (NodeExecState::Completed, total.to_string(), None)
        }
        "number_gt" | "math_threshold" => {
            let threshold: f64 = node
                .config
                .get("threshold")
                .and_then(|s| s.parse().ok())
                .unwrap_or(10.0);
            let raw = incoming.first().map(String::as_str).unwrap_or("0");
            match raw.trim().parse::<f64>() {
                Ok(v) if v.is_finite() => {
                    (NodeExecState::Completed, (v > threshold).to_string(), None)
                }
                _ => (
                    NodeExecState::Failed,
                    String::new(),
                    Some(format!("expected numeric input, got '{raw}'")),
                ),
            }
        }
        "logic_not" | "bool_branch" => {
            let raw = incoming.first().map(String::as_str).unwrap_or("false");
            match raw.trim().to_ascii_lowercase().as_str() {
                "true" => (NodeExecState::Completed, "false".into(), None),
                "false" => (NodeExecState::Completed, "true".into(), None),
                _ => (
                    NodeExecState::Failed,
                    String::new(),
                    Some(format!("expected bool input, got '{raw}'")),
                ),
            }
        }
        "json_format" | "json_wrap" => {
            let payload = json!({
                "node_id": node.id,
                "inputs": incoming,
            });
            (NodeExecState::Completed, payload.to_string(), None)
        }
        "shield_gate" => {
            let joined = incoming.join(" | ");
            (
                NodeExecState::Completed,
                if joined.is_empty() {
                    "approved".into()
                } else {
                    joined
                },
                None,
            )
        }
        "delay_noop" => {
            let sleep_ms = node
                .config
                .get("sleep_ms")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(10)
                .min(2000);
            let node_start = Instant::now();
            while (node_start.elapsed().as_millis() as u64) < sleep_ms {
                if cancel.is_some_and(|c| c.load(Ordering::SeqCst)) {
                    return (
                        NodeExecState::Cancelled,
                        String::new(),
                        Some("cancelled during node execution".into()),
                    );
                }
                if let Some(limit_ms) = deadline_ms {
                    if run_start.elapsed().as_millis() >= limit_ms as u128 {
                        return (
                            NodeExecState::Failed,
                            String::new(),
                            Some(format!("workflow deadline ({limit_ms}ms) exceeded")),
                        );
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            (NodeExecState::Completed, incoming.join(" | "), None)
        }
        "save_result" => (NodeExecState::Completed, incoming.join(" | "), None),
        other => (
            NodeExecState::Failed,
            String::new(),
            Some(format!("unsupported deterministic node_type '{other}'")),
        ),
    }
}

/// Execute a validated deterministic multi-node workflow using zero AI tokens.
pub fn execute_deterministic_workflow(wf: &WorkflowGraph) -> WorkflowRunReport {
    execute_workflow_with_options(wf, &WorkflowExecOptions::default())
}

/// Execute a validated DAG with bounded concurrency, deadline enforcement,
/// approval-token checking, and cooperative `AtomicBool` cancellation.
pub fn execute_workflow_with_options(
    wf: &WorkflowGraph,
    opts: &WorkflowExecOptions,
) -> WorkflowRunReport {
    let max_concurrency = opts.max_concurrency.clamp(1, MAX_CONCURRENCY);
    let (order, layers) = match validate_and_sort_layers(wf) {
        Ok(res) => res,
        Err(errs) => {
            return WorkflowRunReport {
                workflow_id: wf.id.clone(),
                valid: false,
                ok: false,
                cancelled: false,
                timed_out: false,
                max_concurrency,
                ai_tokens_used: 0,
                records: Vec::new(),
                errors: errs,
            };
        }
    };

    let node_map: BTreeMap<&str, &WorkflowNode> =
        wf.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let token_ok = opts
        .approval_token
        .as_deref()
        .is_some_and(is_valid_approval_token);

    let run_start = Instant::now();
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut states: BTreeMap<String, NodeExecState> = wf
        .nodes
        .iter()
        .map(|n| (n.id.clone(), NodeExecState::Queued))
        .collect();
    let mut records_by_id: BTreeMap<String, NodeExecRecord> = BTreeMap::new();
    let mut ok = true;
    let mut cancelled = false;
    let mut timed_out = false;

    for layer in layers {
        if opts
            .cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::SeqCst))
        {
            cancelled = true;
            ok = false;
            for node_id in layer {
                states.insert(node_id.clone(), NodeExecState::Cancelled);
                records_by_id.insert(
                    node_id.clone(),
                    NodeExecRecord {
                        node_id,
                        state: NodeExecState::Cancelled,
                        elapsed_us: 0,
                        output_preview: String::new(),
                        error: Some("cancelled by cooperative signal".into()),
                    },
                );
            }
            continue;
        }
        if let Some(limit_ms) = opts.deadline_ms {
            if run_start.elapsed().as_millis() >= limit_ms as u128 {
                timed_out = true;
                ok = false;
                for node_id in layer {
                    states.insert(node_id.clone(), NodeExecState::Cancelled);
                    records_by_id.insert(
                        node_id.clone(),
                        NodeExecRecord {
                            node_id,
                            state: NodeExecState::Cancelled,
                            elapsed_us: 0,
                            output_preview: String::new(),
                            error: Some(format!(
                                "skipped after workflow deadline ({limit_ms}ms) exceeded"
                            )),
                        },
                    );
                }
                continue;
            }
        }

        let mut runnable: Vec<(&WorkflowNode, Vec<String>)> = Vec::new();
        for node_id in layer {
            let node = node_map[node_id.as_str()];
            let t0 = Instant::now();
            if !node.enabled {
                states.insert(node_id.clone(), NodeExecState::Skipped);
                records_by_id.insert(
                    node_id.clone(),
                    NodeExecRecord {
                        node_id,
                        state: NodeExecState::Skipped,
                        elapsed_us: t0.elapsed().as_micros(),
                        output_preview: String::new(),
                        error: None,
                    },
                );
                continue;
            }

            let incoming_edges: Vec<&WorkflowEdge> =
                wf.edges.iter().filter(|e| e.to_node == node.id).collect();
            let mut blocked_reason: Option<String> = None;
            let mut incoming_vals = Vec::new();
            for edge in &incoming_edges {
                let parent_state = states
                    .get(&edge.from_node)
                    .copied()
                    .unwrap_or(NodeExecState::Idle);
                if parent_state != NodeExecState::Completed {
                    blocked_reason = Some(format!(
                        "upstream '{}' is {}",
                        edge.from_node,
                        parent_state.as_str()
                    ));
                    break;
                }
                if let Some(val) = values.get(&edge.from_node) {
                    if let Some(expected_branch) = edge.conditional_branch {
                        let actual_bool = val.trim().eq_ignore_ascii_case("true");
                        if actual_bool != expected_branch {
                            blocked_reason =
                                Some(format!("conditional branch {} not taken", expected_branch));
                            break;
                        }
                    }
                    incoming_vals.push(val.clone());
                }
            }

            if let Some(reason) = blocked_reason {
                states.insert(node_id.clone(), NodeExecState::Skipped);
                records_by_id.insert(
                    node_id.clone(),
                    NodeExecRecord {
                        node_id,
                        state: NodeExecState::Skipped,
                        elapsed_us: t0.elapsed().as_micros(),
                        output_preview: String::new(),
                        error: Some(reason),
                    },
                );
                continue;
            }

            if node.requires_approval && !wf.permissions_granted && !token_ok {
                ok = false;
                states.insert(node_id.clone(), NodeExecState::WaitingForApproval);
                records_by_id.insert(
                    node_id.clone(),
                    NodeExecRecord {
                        node_id,
                        state: NodeExecState::WaitingForApproval,
                        elapsed_us: t0.elapsed().as_micros(),
                        output_preview: String::new(),
                        error: Some(
                            "node requires explicit human approval or valid --approval-token"
                                .into(),
                        ),
                    },
                );
                continue;
            }

            states.insert(node_id, NodeExecState::Running);
            runnable.push((node, incoming_vals));
        }

        for chunk in runnable.chunks(max_concurrency) {
            let chunk_results: Vec<(String, NodeExecState, String, Option<String>, u128)> =
                std::thread::scope(|scope| {
                    let mut handles = Vec::with_capacity(chunk.len());
                    for (node, incoming) in chunk {
                        let cancel_ref = opts.cancel.as_ref();
                        let deadline_ms = opts.deadline_ms;
                        handles.push(scope.spawn(move || {
                            let t0 = Instant::now();
                            let (state, out, err) = execute_single_node(
                                node,
                                incoming,
                                run_start,
                                deadline_ms,
                                cancel_ref,
                            );
                            (node.id.clone(), state, out, err, t0.elapsed().as_micros())
                        }));
                    }
                    handles
                        .into_iter()
                        .map(|h| {
                            h.join().unwrap_or_else(|_| {
                                (
                                    String::new(),
                                    NodeExecState::Failed,
                                    String::new(),
                                    Some("workflow worker panicked".into()),
                                    0,
                                )
                            })
                        })
                        .collect()
                });

            for (node_id, state, output, error, elapsed_us) in chunk_results {
                if node_id.is_empty() {
                    ok = false;
                    continue;
                }
                match state {
                    NodeExecState::Completed => {
                        values.insert(node_id.clone(), output.clone());
                    }
                    NodeExecState::Cancelled => {
                        cancelled = true;
                        ok = false;
                    }
                    NodeExecState::Failed => {
                        if error.as_deref().is_some_and(|e| e.contains("deadline")) {
                            timed_out = true;
                        }
                        ok = false;
                    }
                    _ => {
                        ok = false;
                    }
                }
                states.insert(node_id.clone(), state);
                records_by_id.insert(
                    node_id.clone(),
                    NodeExecRecord {
                        node_id,
                        state,
                        elapsed_us,
                        output_preview: output.chars().take(120).collect(),
                        error,
                    },
                );
            }
        }
    }

    let records = order
        .into_iter()
        .filter_map(|id| records_by_id.remove(&id))
        .collect();

    WorkflowRunReport {
        workflow_id: wf.id.clone(),
        valid: true,
        ok,
        cancelled,
        timed_out,
        max_concurrency,
        ai_tokens_used: 0,
        records,
        errors: Vec::new(),
    }
}

/// Functional zero-token demo workflow (`ManualTrigger -> Upper -> Count -> Save`).
pub fn deterministic_demo_workflow() -> WorkflowGraph {
    let mut trig_cfg = BTreeMap::new();
    trig_cfg.insert("payload".into(), "AI Orchestra 2.1".into());
    WorkflowGraph {
        schema: WORKFLOW_SCHEMA_VERSION.into(),
        id: "demo-deterministic-pipeline".into(),
        name: "Deterministic Text Pipeline (Zero AI Tokens)".into(),
        kind: GraphKind::WorkflowAutomation,
        permissions_granted: false,
        nodes: vec![
            WorkflowNode {
                id: "n1-trigger".into(),
                label: "Manual Trigger".into(),
                node_type: "manual_trigger".into(),
                category: NodeCategory::Trigger,
                x: 80.0,
                y: 120.0,
                input_port: None,
                output_port: Some(PortType::Text),
                enabled: true,
                requires_approval: false,
                config: trig_cfg,
            },
            WorkflowNode {
                id: "n2-upper".into(),
                label: "Transform: Uppercase".into(),
                node_type: "transform_upper".into(),
                category: NodeCategory::Logic,
                x: 320.0,
                y: 120.0,
                input_port: Some(PortType::Text),
                output_port: Some(PortType::Text),
                enabled: true,
                requires_approval: false,
                config: BTreeMap::new(),
            },
            WorkflowNode {
                id: "n3-count".into(),
                label: "Transform: Char Count".into(),
                node_type: "transform_count_chars".into(),
                category: NodeCategory::Logic,
                x: 560.0,
                y: 120.0,
                input_port: Some(PortType::Text),
                output_port: Some(PortType::Number),
                enabled: true,
                requires_approval: false,
                config: BTreeMap::new(),
            },
            WorkflowNode {
                id: "n4-save".into(),
                label: "Save Result".into(),
                node_type: "save_result".into(),
                category: NodeCategory::Output,
                x: 800.0,
                y: 120.0,
                input_port: Some(PortType::Any),
                output_port: None,
                enabled: true,
                requires_approval: false,
                config: BTreeMap::new(),
            },
        ],
        edges: vec![
            WorkflowEdge {
                id: "e1".into(),
                from_node: "n1-trigger".into(),
                to_node: "n2-upper".into(),
                label: Some("text".into()),
                conditional_branch: None,
            },
            WorkflowEdge {
                id: "e2".into(),
                from_node: "n2-upper".into(),
                to_node: "n3-count".into(),
                label: Some("upper".into()),
                conditional_branch: None,
            },
            WorkflowEdge {
                id: "e3".into(),
                from_node: "n3-count".into(),
                to_node: "n4-save".into(),
                label: Some("number".into()),
                conditional_branch: None,
            },
        ],
    }
}

pub fn workflow_templates_catalog() -> Value {
    json!({
        "schema": WORKFLOW_SCHEMA_VERSION,
        "templates": [
            {"id": "demo-deterministic-pipeline", "status": "functional", "ai_tokens": 0},
            {"id": "local-first-with-cloud-escalation", "status": "planned_live_model"},
            {"id": "coding-agent-with-independent-tests", "status": "planned_live_model"},
            {"id": "scheduled-system-health-check", "status": "planned_sentinel"},
            {"id": "morning-briefing", "status": "planned_life"},
            {"id": "model-benchmark-workflow", "status": "planned_aie"},
            {"id": "research-and-citation-workflow", "status": "planned_atlas"},
            {"id": "verified-experience-retrieval", "status": "planned_vex"},
            {"id": "project-checkpoint-and-handoff", "status": "planned_chronicle"},
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_deterministic_demo_workflow_with_zero_tokens() {
        let wf = deterministic_demo_workflow();
        let report = execute_deterministic_workflow(&wf);
        assert!(report.valid);
        assert!(report.ok);
        assert_eq!(report.ai_tokens_used, 0);
        assert_eq!(report.records.len(), 4);
        assert_eq!(report.records[1].output_preview, "AI ORCHESTRA 2.1");
        assert_eq!(report.records[2].output_preview, "16");
        assert_eq!(report.records[3].output_preview, "16");
    }

    #[test]
    fn rejects_cycles_incompatible_ports_and_secrets() {
        let mut cyc = deterministic_demo_workflow();
        cyc.edges.push(WorkflowEdge {
            id: "e-cycle".into(),
            from_node: "n3-count".into(),
            to_node: "n2-upper".into(),
            label: None,
            conditional_branch: None,
        });
        assert!(validate_and_sort_workflow(&cyc).is_err());

        let mut bad_port = deterministic_demo_workflow();
        bad_port.nodes[1].output_port = Some(PortType::Bool);
        bad_port.nodes[2].input_port = Some(PortType::Number);
        assert!(validate_and_sort_workflow(&bad_port).is_err());

        let mut secret = deterministic_demo_workflow();
        secret.nodes[0]
            .config
            .insert("payload".into(), "api_key=leaked".into());
        assert!(validate_and_sort_workflow(&secret).is_err());
    }

    #[test]
    fn imported_workflow_blocks_approval_gated_node_unless_token_provided() {
        let mut wf = deterministic_demo_workflow();
        wf.permissions_granted = false;
        wf.nodes[1].requires_approval = true;
        let report = execute_deterministic_workflow(&wf);
        assert!(report.valid);
        assert!(!report.ok);
        assert_eq!(report.records[1].state, NodeExecState::WaitingForApproval);
        assert_eq!(report.records[2].state, NodeExecState::Skipped);
        assert_eq!(report.records[3].state, NodeExecState::Skipped);

        // Explicit runtime approval token authorizes gated node.
        let approved = execute_workflow_with_options(
            &wf,
            &WorkflowExecOptions {
                approval_token: Some("orch-approved-1234".into()),
                ..Default::default()
            },
        );
        assert!(approved.ok);
        assert_eq!(approved.records[1].state, NodeExecState::Completed);
        assert_eq!(approved.records[3].output_preview, "16");
    }

    #[test]
    fn cooperative_cancel_and_deadline_enforcement() {
        let mut cfg = BTreeMap::new();
        cfg.insert("sleep_ms".into(), "300".into());
        let wf = WorkflowGraph {
            schema: WORKFLOW_SCHEMA_VERSION.into(),
            id: "cancel-test".into(),
            name: "Cancel Test".into(),
            kind: GraphKind::WorkflowAutomation,
            permissions_granted: false,
            nodes: vec![
                WorkflowNode {
                    id: "n1".into(),
                    label: "Start".into(),
                    node_type: "manual_trigger".into(),
                    category: NodeCategory::Trigger,
                    x: 0.0,
                    y: 0.0,
                    input_port: None,
                    output_port: Some(PortType::Text),
                    enabled: true,
                    requires_approval: false,
                    config: BTreeMap::new(),
                },
                WorkflowNode {
                    id: "n2".into(),
                    label: "Slow".into(),
                    node_type: "delay_noop".into(),
                    category: NodeCategory::Logic,
                    x: 100.0,
                    y: 0.0,
                    input_port: Some(PortType::Text),
                    output_port: Some(PortType::Text),
                    enabled: true,
                    requires_approval: false,
                    config: cfg,
                },
                WorkflowNode {
                    id: "n3".into(),
                    label: "Save".into(),
                    node_type: "save_result".into(),
                    category: NodeCategory::Output,
                    x: 200.0,
                    y: 0.0,
                    input_port: Some(PortType::Text),
                    output_port: None,
                    enabled: true,
                    requires_approval: false,
                    config: BTreeMap::new(),
                },
            ],
            edges: vec![
                WorkflowEdge {
                    id: "e1".into(),
                    from_node: "n1".into(),
                    to_node: "n2".into(),
                    label: None,
                    conditional_branch: None,
                },
                WorkflowEdge {
                    id: "e2".into(),
                    from_node: "n2".into(),
                    to_node: "n3".into(),
                    label: None,
                    conditional_branch: None,
                },
            ],
        };

        // Pre-triggered AtomicBool cooperative cancel.
        let cancel_flag = Arc::new(AtomicBool::new(true));
        let cancel_report = execute_workflow_with_options(
            &wf,
            &WorkflowExecOptions {
                cancel: Some(cancel_flag),
                ..Default::default()
            },
        );
        assert!(!cancel_report.ok);
        assert!(cancel_report.cancelled);
        assert_eq!(cancel_report.records[0].state, NodeExecState::Cancelled);

        // Tight deadline triggers timeout cleanly.
        let timeout_report = execute_workflow_with_options(
            &wf,
            &WorkflowExecOptions {
                deadline_ms: Some(15),
                ..Default::default()
            },
        );
        assert!(!timeout_report.ok);
        assert!(timeout_report.timed_out);
        assert_eq!(timeout_report.records[1].state, NodeExecState::Failed);
        assert_eq!(timeout_report.records[2].state, NodeExecState::Cancelled);
    }

    #[test]
    fn json_round_trip_strips_permissions_and_executes_edited_graph() {
        let wf = deterministic_demo_workflow();
        let mut raw = wf.to_json();
        raw["permissions_granted"] = json!(true);
        let mut parsed = parse_workflow_json(&raw.to_string()).unwrap();
        assert!(!parsed.permissions_granted);
        parsed.nodes.retain(|n| n.id != "n3-count");
        parsed.edges = vec![
            WorkflowEdge {
                id: "e1".into(),
                from_node: "n1-trigger".into(),
                to_node: "n2-upper".into(),
                label: None,
                conditional_branch: None,
            },
            WorkflowEdge {
                id: "e2".into(),
                from_node: "n2-upper".into(),
                to_node: "n4-save".into(),
                label: None,
                conditional_branch: None,
            },
        ];
        let report = execute_deterministic_workflow(&parsed);
        assert!(report.valid);
        assert!(report.ok);
        assert_eq!(report.records.len(), 3);
        assert_eq!(report.records[2].output_preview, "AI ORCHESTRA 2.1");
    }
}
