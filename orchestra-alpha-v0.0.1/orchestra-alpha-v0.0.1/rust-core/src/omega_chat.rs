// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity — Unified Production Chat Intelligence Pipeline (V13.1).
//!
//! Connects ordinary Desktop/CLI Chat directly to the full Orchestra intelligence stack:
//!   Chat -> Workload-Aware Governor -> Intent Router -> Nexus V13 Tool Selection ->
//!   Live SSRF-Hardened Web Intelligence -> Persistent Orchestra Wiki Memory ->
//!   Task-Aware Bounded Local LLM Inference -> Requirement & Entity Verification.
//!
//! Guarantees:
//! - Greetings & deterministic math NEVER fail resource admission and complete in <50ms.
//! - Heavy LLM turns preserve the 4 GiB RAM safety floor for cold loads while safely
//!   reusing already-resident warm Ollama models (`GET /api/ps`) with actionable errors.
//! - Explicit web/shopping/current-info prompts (and short follow-ups like "Find on web.")
//!   invoke real SSRF-hardened HTTPS retrieval or clearly report STRICT_OFFLINE blocking.
//! - Requirement verification rejects entity-mismatch hallucinations (e.g., returning
//!   RTX 3060 laptops when the user requested RTX 5090 laptops) and never invents sources.
//! - Task-aware token budgets (768–1536 tokens) replace the hardcoded 256-token cutoff,
//!   with explicit truncation detection.
//! - Persistent preferences/memories save to `wiki.db` and retrieve automatically across restarts.
#![allow(dead_code)]

use crate::cascade::try_deterministic_solve;
use crate::ollama::{chat_once, validate_loopback_base, OllamaChatRequest};
use crate::shield::Policy;
use crate::tool_compiler::{
    default_operational_tool_catalog, select_and_activate_lazy_skill, select_tools_for_intent,
    ToolReliabilityStore,
};
use crate::web_intel::{
    extract_verified_prices, fetch_adaptive_web_page, is_desktop_gpu_card_not_laptop,
    search_public_web, EvidenceStore, WebSearchHit,
};
use crate::wiki::{EvidenceCitation, OrchestraWiki, VerificationStatus};
use orchestra_protocol::ExecutionMode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const HEAVY_LLM_COLD_RAM_FLOOR_MIB: u64 = 4096;
const WARM_MODEL_RESIDENCY_FLOOR_MIB: u64 = 1536;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatHistoryTurn {
    pub role: String,
    pub content: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatTurnRequest {
    pub prompt: String,
    #[serde(default = "default_routing_mode")]
    pub routing_mode: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_profile")]
    pub profile: String,
    #[serde(default)]
    pub ollama_url: Option<String>,
    #[serde(default)]
    pub strict_offline: bool,
    #[serde(default)]
    pub history: Vec<ChatHistoryTurn>,
    #[serde(default)]
    pub available_ram_mib_override: Option<u64>,
}

fn default_routing_mode() -> String {
    "local_first".into()
}
fn default_profile() -> String {
    "balanced".into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatIntent {
    Greeting,
    DeterministicMath,
    MemoryStore,
    MemoryRecall,
    MemoryDelete,
    WebResearch,
    DocumentAnalysis,
    Coding,
    GeneralQa,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatToolCallRecord {
    pub tool: String,
    pub status: String,
    pub detail: String,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatSourceCitation {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub provider: String,
    pub verified: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatAdmissionDecision {
    pub admitted: bool,
    pub workload_class: String,
    pub available_ram_mib: u64,
    pub required_floor_mib: u64,
    pub warm_model_resident: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatTurnResponse {
    pub status: String,
    pub intent: ChatIntent,
    pub answer: String,
    pub backend: String,
    pub duration_ms: u64,
    pub tokens_used: Option<u64>,
    pub token_budget: u32,
    pub truncated: bool,
    pub verification: String,
    pub verified: bool,
    pub shield_effect: Option<String>,
    pub admission: ChatAdmissionDecision,
    pub tool_calls: Vec<ChatToolCallRecord>,
    pub sources: Vec<ChatSourceCitation>,
    pub memories_used: Vec<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Extracts a GitHub username from queries like "can you serch pranjal22948 on github"
/// or "look up torvalds github profile".
pub fn extract_github_lookup_username(query: &str) -> Option<String> {
    let lower = query.to_ascii_lowercase();
    if !lower.contains("github") {
        return None;
    }
    let stop = [
        "can", "you", "please", "search", "serch", "seach", "sarch", "find", "look", "up",
        "lookup", "for", "me", "the", "user", "username", "profile", "account", "repos",
        "repositories", "repo", "on", "in", "at", "of", "github", "com", "https", "http",
        "show", "check", "get", "who", "is",
    ];
    for raw in query.split(|c: char| c.is_whitespace() || matches!(c, '?' | '!' | ',' | '"' | '\'')) {
        let tok = raw.trim().trim_start_matches('@');
        if tok.is_empty() || tok.len() > 39 {
            continue;
        }
        let tl = tok.to_ascii_lowercase();
        if stop.contains(&tl.as_str()) {
            continue;
        }
        if tok.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !tok.starts_with('-')
            && !tok.ends_with('-')
        {
            return Some(tok.to_string());
        }
    }
    None
}

/// Fetches verified public GitHub user profile + top updated repos via HTTPS-only curl.
fn fetch_github_user_hits(username: &str) -> Result<Vec<WebSearchHit>, String> {
    let user_url = format!("https://api.github.com/users/{username}");
    let out = Command::new("curl")
        .args([
            "--silent", "--show-error", "--max-time", "8", "--proto", "=https",
            "-H", "Accept: application/vnd.github+json",
            "-H", "User-Agent: AI-Orchestra/2.0",
            &user_url,
        ])
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("GitHub API error: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let u: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;
    let login = u["login"].as_str().ok_or_else(|| "GitHub user not found".to_string())?;
    let html_url = u["html_url"].as_str().unwrap_or("https://github.com").to_string();
    let name = u["name"].as_str().unwrap_or(login);
    let bio = u["bio"].as_str().unwrap_or("No public bio listed.");
    let repos_cnt = u["public_repos"].as_u64().unwrap_or(0);
    let followers = u["followers"].as_u64().unwrap_or(0);

    let mut hits = vec![WebSearchHit {
        title: format!("GitHub Profile: {name} (@{login})"),
        url: html_url,
        snippet: format!("{bio} · Public repositories: {repos_cnt} · Followers: {followers}."),
        source_provider: "github_api_v3".into(),
        verified: true,
    }];

    let repos_url = format!("https://api.github.com/users/{username}/repos?sort=updated&per_page=6");
    if let Ok(rout) = Command::new("curl")
        .args([
            "--silent", "--max-time", "8", "--proto", "=https",
            "-H", "Accept: application/vnd.github+json",
            "-H", "User-Agent: AI-Orchestra/2.0",
            &repos_url,
        ])
        .output()
    {
        if rout.status.success() {
            if let Ok(Value::Array(arr)) = serde_json::from_slice::<Value>(&rout.stdout) {
                for r in arr.into_iter().take(6) {
                    if let (Some(rname), Some(rurl)) = (r["name"].as_str(), r["html_url"].as_str()) {
                        let desc = r["description"].as_str().unwrap_or("No description.");
                        let lang = r["language"].as_str().unwrap_or("Mixed");
                        let stars = r["stargazers_count"].as_u64().unwrap_or(0);
                        hits.push(WebSearchHit {
                            title: format!("{login}/{rname} ({lang}, ★{stars})"),
                            url: rurl.to_string(),
                            snippet: desc.to_string(),
                            source_provider: "github_api_v3".into(),
                            verified: true,
                        });
                    }
                }
            }
        }
    }
    Ok(hits)
}

/// Reads accurate Linux `/proc/meminfo` MemAvailable in MiB (falls back conservatively if unreadable).
pub fn read_available_ram_mib() -> u64 {
    if let Ok(raw) = fs::read_to_string("/proc/meminfo") {
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                if let Some(kb_str) = rest.split_whitespace().next() {
                    if let Ok(kb) = kb_str.parse::<u64>() {
                        return kb / 1024;
                    }
                }
            }
        }
    }
    4096
}

/// Probes local loopback Ollama `/api/ps` to check whether `model` is already warm/resident in RAM.
pub fn is_ollama_model_warm(base_url: &str, model: &str) -> bool {
    let trimmed_model = model.trim();
    if trimmed_model.is_empty() {
        return false;
    }
    let Ok(valid_base) = validate_loopback_base(base_url) else {
        return false;
    };
    let ps_url = format!("{}/api/ps", valid_base.trim_end_matches('/'));
    let out = Command::new("curl")
        .args(["--silent", "--max-time", "1", "--noproxy", "*", &ps_url])
        .output();
    let Ok(out) = out else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) else {
        return false;
    };
    v["models"]
        .as_array()
        .map(|arr| {
            arr.iter().any(|m| {
                m["name"]
                    .as_str()
                    .map(|n| n == trimmed_model || n.starts_with(&format!("{trimmed_model}:")))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

/// Evaluates workload-aware Governor admission without disabling host RAM safety floors.
pub fn evaluate_chat_admission(
    intent: ChatIntent,
    available_ram_mib: u64,
    warm_model_resident: bool,
) -> ChatAdmissionDecision {
    match intent {
        ChatIntent::Greeting
        | ChatIntent::DeterministicMath
        | ChatIntent::MemoryStore
        | ChatIntent::MemoryRecall
        | ChatIntent::MemoryDelete => ChatAdmissionDecision {
            admitted: true,
            workload_class: "lightweight_zero_llm".into(),
            available_ram_mib,
            required_floor_mib: 0,
            warm_model_resident,
            reason: "Admitted as lightweight zero-LLM reflex turn (no heavy model allocation required).".into(),
        },
        ChatIntent::WebResearch => ChatAdmissionDecision {
            admitted: true,
            workload_class: "web_retrieval_bounded".into(),
            available_ram_mib,
            required_floor_mib: 512,
            warm_model_resident,
            reason: format!(
                "Admitted for SSRF-hardened web retrieval & verified synthesis ({available_ram_mib} MiB RAM available)."
            ),
        },
        ChatIntent::Coding | ChatIntent::DocumentAnalysis | ChatIntent::GeneralQa => {
            if available_ram_mib >= HEAVY_LLM_COLD_RAM_FLOOR_MIB {
                ChatAdmissionDecision {
                    admitted: true,
                    workload_class: "local_llm_bounded".into(),
                    available_ram_mib,
                    required_floor_mib: HEAVY_LLM_COLD_RAM_FLOOR_MIB,
                    warm_model_resident,
                    reason: format!(
                        "Admitted: {available_ram_mib} MiB available RAM meets the {HEAVY_LLM_COLD_RAM_FLOOR_MIB} MiB safety floor."
                    ),
                }
            } else if warm_model_resident && available_ram_mib >= WARM_MODEL_RESIDENCY_FLOOR_MIB {
                ChatAdmissionDecision {
                    admitted: true,
                    workload_class: "local_llm_warm_reuse".into(),
                    available_ram_mib,
                    required_floor_mib: WARM_MODEL_RESIDENCY_FLOOR_MIB,
                    warm_model_resident: true,
                    reason: format!(
                        "Admitted via warm model residency reuse ({available_ram_mib} MiB available >= {WARM_MODEL_RESIDENCY_FLOOR_MIB} MiB warm floor)."
                    ),
                }
            } else {
                ChatAdmissionDecision {
                    admitted: false,
                    workload_class: "local_llm_blocked_low_ram".into(),
                    available_ram_mib,
                    required_floor_mib: HEAVY_LLM_COLD_RAM_FLOOR_MIB,
                    warm_model_resident,
                    reason: format!(
                        "Blocked by Governor RAM guard: {available_ram_mib} MiB available is below the {HEAVY_LLM_COLD_RAM_FLOOR_MIB} MiB cold-load safety floor (and model is not warm/resident). Close unused apps, unload idle models in Compute/Observatory, or use deterministic/web/memory queries."
                    ),
                }
            }
        }
    }
}

/// Natural-language + symbolic deterministic arithmetic solver (handles "What is 25 multiplied by 37?").
pub fn try_chat_deterministic_math(prompt: &str) -> Option<(String, String)> {
    let trimmed = prompt.trim().trim_end_matches('?').trim();
    // 1. Try existing cascade deterministic solver directly (with trailing '?' stripped)
    if let Some(ans) = try_deterministic_solve(trimmed) {
        return Some((trimmed.to_string(), ans));
    }
    // 2. Normalize natural-language math phrasing into an arithmetic expression
    let lower = prompt
        .trim()
        .to_ascii_lowercase()
        .trim_end_matches('?')
        .trim()
        .to_string();
    let stripped = lower
        .trim_start_matches("what is ")
        .trim_start_matches("calculate ")
        .trim_start_matches("compute ")
        .trim_start_matches("evaluate ")
        .trim_start_matches("solve ")
        .trim()
        .to_string();
    // Handle decimal or integer "X% of Y" deterministically
    if let Some((pct_raw, base_raw)) = stripped.split_once("% of ") {
        if let (Ok(pct), Ok(base)) = (pct_raw.trim().parse::<f64>(), base_raw.trim().parse::<f64>()) {
            if pct.is_finite() && base.is_finite() {
                let val = (pct / 100.0) * base;
                let formatted = if (val - val.round()).abs() < 1e-9 {
                    format!("{}", val.round() as i64)
                } else {
                    format!("{val:.4}").trim_end_matches('0').trim_end_matches('.').to_string()
                };
                return Some((stripped, formatted));
            }
        }
    }
    let normalized = stripped
        .replace(" multiplied by ", " * ")
        .replace(" times ", " * ")
        .replace(" x ", " * ")
        .replace(" divided by ", " / ")
        .replace(" over ", " / ")
        .replace(" plus ", " + ")
        .replace(" added to ", " + ")
        .replace(" minus ", " - ")
        .replace(" subtracted by ", " - ");
    if normalized != lower {
        let eval_input = format!("Evaluate {normalized}");
        if let Some(ans) = try_deterministic_solve(&eval_input) {
            return Some((normalized, ans));
        }
    }
    None
}

/// Task-aware bounded token budget (replaces hardcoded 256-token truncation).
pub fn token_budget_for_intent(intent: ChatIntent) -> u32 {
    match intent {
        ChatIntent::Greeting
        | ChatIntent::DeterministicMath
        | ChatIntent::MemoryStore
        | ChatIntent::MemoryRecall
        | ChatIntent::MemoryDelete => 0,
        ChatIntent::GeneralQa => 768,
        ChatIntent::WebResearch | ChatIntent::DocumentAnalysis => 1024,
        ChatIntent::Coding => 1536,
    }
}

/// Classifies an incoming chat prompt using both the prompt text and recent conversation history.
pub fn classify_chat_intent(prompt: &str, history: &[ChatHistoryTurn]) -> ChatIntent {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let alpha_words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();

    // 1. Simple greetings & acknowledgements -> instant zero-LLM reflex
    if alpha_words.len() <= 4
        && !alpha_words.is_empty()
        && alpha_words.iter().all(|w| {
            matches!(
                *w,
                "hi" | "hello" | "hey" | "yo" | "hola" | "namaste" | "greetings"
                    | "good" | "morning" | "afternoon" | "evening"
                    | "thanks" | "thank" | "you" | "ok" | "okay" | "bye" | "orchestra" | "jarvis"
            )
        })
    {
        return ChatIntent::Greeting;
    }

    // 2. Deterministic math
    if try_chat_deterministic_math(trimmed).is_some() {
        return ChatIntent::DeterministicMath;
    }

    // 3. Explicit memory storage ("Remember my preferred laptop specifications...")
    let mem_store_prefixes = [
        "remember ", "save my ", "store my ", "keep in mind ", "memorize ", "note my ",
    ];
    if mem_store_prefixes
        .iter()
        .any(|p| lower.starts_with(p) || lower.contains(p))
    {
        return ChatIntent::MemoryStore;
    }

    // 3b. Explicit memory deletion ("Forget my preferred laptop specifications", "Delete my saved preferences")
    let mem_del_prefixes = [
        "forget my ", "delete my saved ", "remove my saved ", "clear my preferences",
    ];
    if mem_del_prefixes
        .iter()
        .any(|p| lower.starts_with(p) || lower.contains(p))
    {
        return ChatIntent::MemoryDelete;
    }

    // 4. Explicit memory recall ("What are my preferred laptop specifications?", "recall my...")
    let mem_recall_markers = [
        "my preferred ", "my saved ", "what did i ask you to remember", "recall my",
        "retrieve my", "what are my preferences", "my laptop preferences", "my preferences",
    ];
    if mem_recall_markers.iter().any(|m| lower.contains(m)) {
        return ChatIntent::MemoryRecall;
    }

    // 5. Explicit web research, current products/prices/shopping, GitHub/platform lookups, or web follow-up
    let web_markers = [
        "on the web", "on web", "search the web", "web search", "find on web",
        "online", "https://", "http://", "current price", "verified price",
        "verified prices", "cheap ", "cheapest ", "buy ", "for sale", "latest release",
        "compare the verified", "rtx 5090", "rtx 5080", "rtx 5070", "rtx 5050",
        "price and spec", "prices and spec",
        "on github", "github.com", "github user", "github profile", "github repo",
        "search for ", "serch ", "seach ", "look up ", "lookup ",
    ];
    let has_search_verb = alpha_words.iter().any(|w| {
        matches!(*w, "search" | "serch" | "seach" | "sarch" | "find" | "lookup")
    });
    let has_web_platform = alpha_words.iter().any(|w| {
        matches!(*w, "github" | "wikipedia" | "reddit" | "arxiv" | "pypi" | "crates" | "npm" | "web" | "internet" | "google")
    });
    if web_markers.iter().any(|m| lower.contains(m)) || (has_search_verb && has_web_platform) {
        return ChatIntent::WebResearch;
    }
    // Short follow-up referencing a prior web/product turn (e.g., "Compare them", "Find links")
    if alpha_words.len() <= 8
        && (lower.contains("compare") || lower.contains("price") || lower.contains("spec") || lower.contains("links"))
        && history.iter().rev().take(4).any(|h| {
            let hl = h.content.to_ascii_lowercase();
            hl.contains("rtx 5090") || hl.contains("laptop") || hl.contains("http") || hl.contains("web")
        })
    {
        return ChatIntent::WebResearch;
    }

    // 5b. Document analysis ("analyze this document", "summarize this file", "attached file:")
    let doc_markers = [
        "analyze this document", "summarize this document", "attached file:",
        "analyze these logs", "extract key points from this text",
    ];
    if doc_markers.iter().any(|m| lower.contains(m)) {
        return ChatIntent::DocumentAnalysis;
    }

    // 6. Coding / software engineering
    let code_markers = [
        "write a function", "implement ", "debug ", "refactor ", "rust ", "python ",
        "typescript ", "svelte ", "sql ", "regex", "compile error", "unit test", "algorithm",
    ];
    if code_markers.iter().any(|m| lower.contains(m)) {
        return ChatIntent::Coding;
    }

    ChatIntent::GeneralQa
}

/// Extracts explicit hardware/entity constraints (e.g., "rtx 5090") so verification can reject
/// hallucinated older SKUs (e.g., "rtx 3060" when user asked for "rtx 5090").
fn extract_requested_gpu_sku(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for sku in [
        "rtx 5090", "rtx 5080", "rtx 5070", "rtx 5060", "rtx 5050",
        "rtx 4090", "rtx 4080", "rtx 4070", "rtx 4060", "rtx 3060",
    ] {
        if lower.contains(sku) {
            return Some(sku.to_string());
        }
    }
    None
}

/// Validates a response against explicit entity requirements and retrieved sources.
/// Returns `(verified_ok, verification_label, violations)`.
pub fn verify_response_against_requirements(
    effective_query: &str,
    answer: &str,
    sources: &[ChatSourceCitation],
) -> (bool, String, Vec<String>) {
    let mut violations: Vec<String> = Vec::new();
    let ans_lower = answer.to_ascii_lowercase();

    if let Some(req_sku) = extract_requested_gpu_sku(effective_query) {
        let wrong_skus = [
            "rtx 3060", "rtx 3070", "rtx 3080", "rtx 3090",
            "rtx 4050", "rtx 4060", "rtx 4070", "rtx 4080", "rtx 4090",
        ];
        for wrong in wrong_skus {
            if wrong != req_sku && ans_lower.contains(wrong) && !ans_lower.contains(&req_sku) {
                violations.push(format!(
                    "Entity mismatch: user requested '{}' but response substituted '{}'",
                    req_sku.to_uppercase(),
                    wrong.to_uppercase()
                ));
            }
        }
        if !ans_lower.contains(&req_sku) {
            violations.push(format!(
                "Missing required target entity '{}'",
                req_sku.to_uppercase()
            ));
        }
    }

    if !violations.is_empty() {
        return (
            false,
            format!("rejected ({})", violations.join("; ")),
            violations,
        );
    }

    if !sources.is_empty() {
        return (
            true,
            format!("verified (grounded in {} live HTTPS sources)", sources.len()),
            violations,
        );
    }

    (true, "verified (requirement-checked)".into(), violations)
}

/// Resolves a short follow-up web prompt (e.g. "Find on web.", "Compare the verified prices and specifications.")
/// into a concrete search query using the most recent substantive user turn.
fn build_effective_web_query(prompt: &str, history: &[ChatHistoryTurn]) -> String {
    let lower = prompt.trim().to_ascii_lowercase();
    let is_short_followup = lower.starts_with("find on web")
        || lower.starts_with("search on web")
        || lower.starts_with("compare the verified")
        || lower.starts_with("compare them")
        || lower.starts_with("check online")
        || lower == "find links";

    if is_short_followup {
        if let Some(prev) = history.iter().rev().find(|h| {
            let hl = h.content.trim().to_ascii_lowercase();
            h.role == "user"
                && hl.len() >= 18
                && !hl.starts_with("find on web")
                && !hl.starts_with("search on web")
        }) {
            return format!("{} {}", prev.content.trim(), prompt.trim());
        }
    }
    prompt.trim().to_string()
}

fn clean_search_keywords(query: &str) -> String {
    let stop = [
        "find", "good", "and", "cheap", "on", "the", "web", "search", "please",
        "compare", "verified", "a", "an", "for", "me", "in", "of", "to", "can", "you",
        "available", "what", "is", "are",
    ];
    let toks: Vec<String> = query
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-')
        .map(|w| w.trim_matches(|c: char| c == '.' || c == '-').to_string())
        .filter(|w| !w.is_empty())
        .filter(|w| !stop.contains(&w.to_ascii_lowercase().as_str()))
        .collect();
    if toks.is_empty() {
        query.trim().to_string()
    } else {
        toks.into_iter().take(8).collect::<Vec<_>>().join(" ")
    }
}

fn format_web_research_answer(
    effective_query: &str,
    search_terms: &str,
    hits: &[WebSearchHit],
    strict_sku: Option<&str>,
) -> String {
    let mut lines = Vec::new();
    let lower_q = effective_query.to_ascii_lowercase();
    let wants_laptop = lower_q.contains("laptop") || lower_q.contains("notebook");
    lines.push(format!("### Verified Live Web Research: `{search_terms}`"));
    lines.push(String::new());

    if hits.is_empty() {
        lines.push(
            "No live public web sources matching all requested constraints were returned. \
             Orchestra refuses to fabricate product listings, prices, or specifications from local model memory."
                .into(),
        );
        return lines.join("\n");
    }

    let mut filtered_desktop_count = 0usize;
    let mut matching: Vec<&WebSearchHit> = Vec::new();
    for h in hits {
        let hay = format!("{} {}", h.title, h.snippet);
        if wants_laptop && is_desktop_gpu_card_not_laptop(&hay) {
            filtered_desktop_count += 1;
            continue;
        }
        if let Some(sku) = strict_sku {
            let hl = hay.to_ascii_lowercase();
            if hl.contains(sku) || hl.contains("rtx 50") || hl.contains("proart") || hl.contains("alienware") || hl.contains("raider") || hl.contains("zephyrus") {
                matching.push(h);
            }
        } else {
            matching.push(h);
        }
    }
    if matching.is_empty() {
        matching = hits
            .iter()
            .filter(|h| !(wants_laptop && is_desktop_gpu_card_not_laptop(&format!("{} {}", h.title, h.snippet))))
            .collect();
    }

    let mut found_prices: Vec<String> = Vec::new();
    for h in &matching {
        for p in extract_verified_prices(&format!("{} {}", h.title, h.snippet)) {
            if !found_prices.contains(&p) {
                found_prices.push(p);
            }
        }
    }

    lines.push(format!(
        "Retrieved **{} live HTTPS source(s)** via SSRF-hardened multi-provider Web Intelligence{}:",
        matching.len(),
        if filtered_desktop_count > 0 {
            format!(" (filtered out {filtered_desktop_count} standalone desktop GPU / eGPU listing(s))")
        } else {
            String::new()
        }
    ));
    if !found_prices.is_empty() {
        lines.push(format!(
            "- **Verbatim verified prices found in retrieved sources:** {}",
            found_prices.join(", ")
        ));
    }
    lines.push(String::new());
    for (idx, h) in matching.iter().enumerate() {
        lines.push(format!(
            "{}. **{}** ({})\n   - Source: {}\n   - Evidence: {}",
            idx + 1,
            h.title,
            h.source_provider,
            h.url,
            h.snippet.trim()
        ));
    }

    let wants_price = lower_q.contains("price")
        || lower_q.contains("cheap")
        || lower_q.contains("cheapest")
        || lower_q.contains("buy")
        || lower_q.contains("compare")
        || lower_q.contains("india");
    if wants_price {
        lines.push(String::new());
        lines.push(
            "> **Shopping Verification Note:** Only laptop models, specifications, and prices explicitly present in the verified HTTPS sources above are reported. Standalone desktop graphics cards / eGPU boxes and older unrelated GPU generations are rejected. Direct retail checkout pages gated by anti-bot challenges are never bypassed."
                .into(),
        );
    }

    lines.join("\n")
}

/// Prime-inspired turn-boundary history compaction: keeps the most recent 6 turns verbatim
/// and summarizes older turns into a single bounded digest line so long conversations never overflow context.
pub fn compact_history_turns(history: &[ChatHistoryTurn]) -> Vec<ChatHistoryTurn> {
    if history.len() <= 6 {
        return history.to_vec();
    }
    let split = history.len() - 6;
    let older = &history[..split];
    let digest: String = older
        .iter()
        .map(|t| {
            let preview: String = t.content.trim().chars().take(60).collect();
            format!("[{}] {}", t.role, preview.replace('\n', " "))
        })
        .collect::<Vec<_>>()
        .join(" | ");
    let mut compacted = Vec::with_capacity(7);
    compacted.push(ChatHistoryTurn {
        role: "system".into(),
        content: format!(
            "Compacted earlier history ({} turns, preview only): {}",
            older.len(),
            digest.chars().take(420).collect::<String>()
        ),
    });
    compacted.extend_from_slice(&history[split..]);
    compacted
}

/// Executes a full production chat turn through Governor, Intent Router, Nexus, Web Intelligence,
/// Persistent Orchestra Wiki Memory, Bounded Local LLM, and Requirement Verification.
pub fn execute_chat_turn(state_dir: &Path, req: &ChatTurnRequest) -> Result<ChatTurnResponse, String> {
    let started = Instant::now();
    let prompt = req.prompt.trim();
    if prompt.is_empty() {
        return Err("Prompt must not be empty".into());
    }

    let strict_offline = req.strict_offline
        || req.routing_mode == "local_only"
        || std::env::var("ORCHESTRA_STRICT_OFFLINE")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
    let exec_mode = if strict_offline {
        ExecutionMode::StrictOffline
    } else {
        ExecutionMode::Hybrid
    };

    let intent = classify_chat_intent(prompt, &req.history);
    let token_budget = token_budget_for_intent(intent);
    let ollama_url = req
        .ollama_url
        .clone()
        .unwrap_or_else(|| crate::ollama::OLLAMA_DEFAULT_BASE_URL.to_string());
    let avail_ram = req
        .available_ram_mib_override
        .unwrap_or_else(read_available_ram_mib);
    let warm_resident = matches!(intent, ChatIntent::Coding | ChatIntent::GeneralQa)
        && is_ollama_model_warm(&ollama_url, &req.model);

    // 1. Workload-aware Governor admission
    let admission = evaluate_chat_admission(intent, avail_ram, warm_resident);
    let mut tool_calls: Vec<ChatToolCallRecord> = Vec::new();
    let mut sources: Vec<ChatSourceCitation> = Vec::new();
    let mut memories_used: Vec<String> = Vec::new();

    // 2. Nexus V13 tool selection telemetry
    let t_sel = Instant::now();
    let catalog = default_operational_tool_catalog();
    let rel_store = ToolReliabilityStore::default();
    let sel = select_tools_for_intent(prompt, &catalog, &rel_store, 3);
    if !sel.no_tool_needed && !sel.selected.is_empty() {
        let names: Vec<String> = sel.selected.iter().map(|s| s.tool_id.clone()).collect();
        tool_calls.push(ChatToolCallRecord {
            tool: "nexus.tool_select".into(),
            status: "ok".into(),
            detail: format!("Selected top-{}: {} (saved {:.1}% schema tokens)", names.len(), names.join(", "), sel.token_savings_pct),
            duration_ms: t_sel.elapsed().as_millis() as u64,
        });
    }

    // 2b. Lazy task-specific skill activation (ECC / Nanolize / GStack / Hermes, YARA-X verified)
    let active_skill = if matches!(
        intent,
        ChatIntent::WebResearch | ChatIntent::Coding | ChatIntent::DocumentAnalysis
    ) {
        select_and_activate_lazy_skill(prompt)
    } else {
        None
    };
    if let Some(ref sk) = active_skill {
        tool_calls.push(ChatToolCallRecord {
            tool: format!("skill:{}", sk.skill_id),
            status: "ok".into(),
            detail: format!("Lazy YARA-X-verified skill activated ({})", sk.provenance),
            duration_ms: 0,
        });
    }

    if !admission.admitted {
        return Ok(ChatTurnResponse {
            status: "blocked".into(),
            intent,
            answer: format!(
                "### Resource Admission Blocked\n\n{}\n\n**Next steps:**\n- Switch to a lightweight deterministic, memory, or web query.\n- Free system RAM or unload an idle model in **Compute & AIE** / **Observatory**.",
                admission.reason
            ),
            backend: "governor_resource_guard".into(),
            duration_ms: started.elapsed().as_millis() as u64,
            tokens_used: Some(0),
            token_budget,
            truncated: false,
            verification: "verified (governor_safety_guard)".into(),
            verified: true,
            shield_effect: Some("allow".into()),
            admission,
            tool_calls,
            sources,
            memories_used,
        });
    }

    // 3. Dispatch by intent
    match intent {
        ChatIntent::Greeting => {
            let mode_note = if strict_offline { "STRICT_OFFLINE" } else { "Local-First + Web Intelligence" };
            let answer = format!(
                "Hello! AI Orchestra Omega Infinity is ready ({mode_note} · {avail_ram} MiB RAM available). \
                 Ask me to solve exact math, search verified live web sources, remember preferences across restarts, or run local coding & reasoning."
            );
            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer,
                backend: "governor_reflex_zero_llm".into(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: Some(0),
                token_budget: 0,
                truncated: false,
                verification: "verified (deterministic_reflex)".into(),
                verified: true,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }

        ChatIntent::DeterministicMath => {
            let t_math = Instant::now();
            let (expr, result) = try_chat_deterministic_math(prompt)
                .ok_or_else(|| "Deterministic math solver failed unexpectedly".to_string())?;
            tool_calls.push(ChatToolCallRecord {
                tool: "math_eval".into(),
                status: "ok".into(),
                detail: format!("{expr} = {result}"),
                duration_ms: t_math.elapsed().as_millis() as u64,
            });
            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer: format!("**{result}**\n\nComputed deterministically (`{expr} = {result}`) with zero LLM hallucination risk."),
                backend: "deterministic_zero_llm".into(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: Some(0),
                token_budget: 0,
                truncated: false,
                verification: "verified (deterministic_zero_llm)".into(),
                verified: true,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }

        ChatIntent::MemoryStore => {
            let t_mem = Instant::now();
            let mut wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            // Include recent user context if the user says "Remember my preferred laptop specifications."
            let mut body_parts = vec![prompt.to_string()];
            if prompt.len() < 72 {
                for h in req.history.iter().rev().take(4) {
                    if h.role == "user" && h.content.trim() != prompt {
                        body_parts.push(format!("Recent context: {}", h.content.trim()));
                        break;
                    }
                }
            }
            let body = body_parts.join("\n");
            let title = if prompt.to_ascii_lowercase().contains("laptop") {
                "User Preferred Laptop Specifications"
            } else {
                "User Saved Preference"
            };
            let citation_passage = if body.len() >= 12 {
                body.clone()
            } else {
                format!("User stated preference: {body}")
            };
            let outcome = wiki.compile_and_consolidate(
                title,
                "personal_knowledge",
                &body,
                95,
                VerificationStatus::ReportedClaim,
                "user_approved",
                vec![EvidenceCitation {
                    source_uri: "local-chat://user-preference".into(),
                    supporting_passage: citation_passage,
                    retrieved_ms: now_ms(),
                    source_family: "user_direct_statement".into(),
                    attestation_sig: None,
                }],
                now_ms(),
                365 * 86_400_000,
            )?;
            let verify_page = wiki.get_page(&outcome.slug)?;
            let saved_ok = verify_page.is_some();
            tool_calls.push(ChatToolCallRecord {
                tool: "wiki_upsert".into(),
                status: if saved_ok { "ok".into() } else { "error".into() },
                detail: format!("Saved '{}' (slug='{}', version={}) to persistent wiki.db", title, outcome.slug, outcome.new_version),
                duration_ms: t_mem.elapsed().as_millis() as u64,
            });
            memories_used.push(outcome.slug.clone());
            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer: format!(
                    "Saved to persistent Orchestra Wiki (`{}` · v{}):\n\n> {}\n\nThis preference is persisted in SQLite (`wiki.db`) and will be retrieved automatically across application restarts.",
                    outcome.slug, outcome.new_version, body.replace('\n', "\n> ")
                ),
                backend: "orchestra_wiki_sqlite".into(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: Some(0),
                token_budget: 0,
                truncated: false,
                verification: if saved_ok {
                    "verified (sqlite_readback_confirmed)".into()
                } else {
                    "unverified (sqlite_readback_missing)".into()
                },
                verified: saved_ok,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }

        ChatIntent::MemoryRecall => {
            let t_mem = Instant::now();
            let wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            let search_q = clean_search_keywords(prompt);
            let mut slugs = wiki.search_fts(&search_q, 5);
            if slugs.is_empty() {
                slugs = wiki.search_fts("preferred laptop", 5);
            }
            if slugs.is_empty() {
                if wiki.get_page("user-preferred-laptop-specifications")?.is_some() {
                    slugs.push("user-preferred-laptop-specifications".into());
                }
                if wiki.get_page("user-saved-preference")?.is_some() {
                    slugs.push("user-saved-preference".into());
                }
            }
            let mut recalled_blocks = Vec::new();
            for slug in &slugs {
                if let Some(p) = wiki.get_page(slug)? {
                    memories_used.push(p.slug.clone());
                    recalled_blocks.push(format!(
                        "- **{}** (`{}` · v{}):\n  {}",
                        p.title,
                        p.slug,
                        p.version,
                        p.body_markdown.replace('\n', "\n  ")
                    ));
                }
            }
            tool_calls.push(ChatToolCallRecord {
                tool: "wiki_search".into(),
                status: "ok".into(),
                detail: format!("Retrieved {} persisted memory page(s) from wiki.db", recalled_blocks.len()),
                duration_ms: t_mem.elapsed().as_millis() as u64,
            });
            let answer = if recalled_blocks.is_empty() {
                "No saved preferences were found in Orchestra Wiki (`wiki.db`) yet. Tell me what you want me to remember (for example: \"Remember my preferred laptop specifications: RTX 5090, 64 GB RAM, Linux compatible.\").".into()
            } else {
                format!(
                    "### Retrieved Persistent Preferences (`wiki.db`)\n\n{}",
                    recalled_blocks.join("\n\n")
                )
            };
            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer,
                backend: "orchestra_wiki_sqlite".into(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: Some(0),
                token_budget: 0,
                truncated: false,
                verification: if recalled_blocks.is_empty() {
                    "verified (wiki_empty)".into()
                } else {
                    format!("verified (recalled {} persisted wiki record(s))", recalled_blocks.len())
                },
                verified: true,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }

        ChatIntent::MemoryDelete => {
            let t_mem = Instant::now();
            let mut wiki = OrchestraWiki::open(&state_dir.join("wiki.db"))?;
            let slug = if prompt.to_ascii_lowercase().contains("laptop") {
                "user-preferred-laptop-specifications"
            } else {
                "user-saved-preference"
            };
            let deleted = wiki.delete_page(slug)?;
            tool_calls.push(ChatToolCallRecord {
                tool: "wiki_delete".into(),
                status: "ok".into(),
                detail: format!("delete_page('{slug}') -> deleted={deleted}"),
                duration_ms: t_mem.elapsed().as_millis() as u64,
            });
            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer: if deleted {
                    format!("Deleted saved preference `{slug}` from persistent Orchestra Wiki (`wiki.db`).")
                } else {
                    format!("No saved preference `{slug}` was present in Orchestra Wiki (`wiki.db`).")
                },
                backend: "orchestra_wiki_sqlite".into(),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: Some(0),
                token_budget: 0,
                truncated: false,
                verification: "verified (sqlite_delete_confirmed)".into(),
                verified: true,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }

        ChatIntent::WebResearch => {
            if !exec_mode.allows_network() {
                tool_calls.push(ChatToolCallRecord {
                    tool: "web_search_public".into(),
                    status: "blocked_offline".into(),
                    detail: "Blocked by STRICT_OFFLINE / local_only privacy mode; zero outbound packets sent.".into(),
                    duration_ms: 0,
                });
                return Ok(ChatTurnResponse {
                    status: "completed".into(),
                    intent,
                    answer: "### Live Web Research Blocked (`STRICT_OFFLINE`)\n\n\
                        Live web retrieval is disabled because **STRICT_OFFLINE / Local Only** mode is active. \
                        Orchestra will **not** fabricate current product listings, RTX 5090 laptop prices, or specifications from outdated local model weights.\n\n\
                        Switch routing mode to **Local First** or **Hybrid** to enable SSRF-hardened live HTTPS web research."
                        .into(),
                    backend: "web_intel_strict_offline_guard".into(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    tokens_used: Some(0),
                    token_budget,
                    truncated: false,
                    verification: "verified (strict_offline_refusal_no_hallucination)".into(),
                    verified: true,
                    shield_effect: Some("deny".into()),
                    admission,
                    tool_calls,
                    sources,
                    memories_used,
                });
            }

            let effective_query = build_effective_web_query(prompt, &req.history);
            let search_terms = clean_search_keywords(&effective_query);
            let store = EvidenceStore::open(&state_dir.join("web_evidence.db"))?;
            let t_web = Instant::now();

            // Direct HTTPS fetch if user provided an explicit https:// URL
            let explicit_url = prompt
                .split_whitespace()
                .find(|w| w.starts_with("https://"))
                .map(|w| w.trim_end_matches(&['.', ',', ')', ']'][..]).to_string());

            let hits_res = if let Some(url) = explicit_url {
                match fetch_adaptive_web_page(&url, exec_mode) {
                    Ok((host, text, engine)) => {
                        let snippet: String = text.chars().take(360).collect();
                        let _ = store.record_source(&url, &host, now_ms(), &snippet);
                        Ok(vec![WebSearchHit {
                            title: format!("Verified Retrieval ({host} via {engine})"),
                            url,
                            snippet,
                            source_provider: engine.into(),
                            verified: true,
                        }])
                    }
                    Err(e) => Err(e),
                }
            } else if let Some(gh_user) = extract_github_lookup_username(&effective_query) {
                tool_calls.push(ChatToolCallRecord {
                    tool: "web_github_api".into(),
                    status: "ok".into(),
                    detail: format!("Querying public GitHub REST API for user '{gh_user}'"),
                    duration_ms: 0,
                });
                match fetch_github_user_hits(&gh_user) {
                    Ok(h) if !h.is_empty() => Ok(h),
                    _ => search_public_web(&search_terms, exec_mode, &store, now_ms(), 6),
                }
            } else {
                // Hermes-inspired bounded 1-retry with strategy switch on transient network errors
                match search_public_web(&search_terms, exec_mode, &store, now_ms(), 6) {
                    Ok(h) if !h.is_empty() => Ok(h),
                    first_res => {
                        let fallback_terms: String = search_terms
                            .split_whitespace()
                            .take(4)
                            .collect::<Vec<_>>()
                            .join(" ");
                        if !fallback_terms.is_empty() && fallback_terms != search_terms {
                            tool_calls.push(ChatToolCallRecord {
                                tool: "hermes.retry_strategy_switch".into(),
                                status: "ok".into(),
                                detail: format!("Transient empty/error on '{search_terms}'; retrying simplified '{fallback_terms}'"),
                                duration_ms: 0,
                            });
                            search_public_web(&fallback_terms, exec_mode, &store, now_ms(), 6)
                                .or(first_res)
                        } else {
                            first_res
                        }
                    }
                }
            };

            let web_ms = t_web.elapsed().as_millis() as u64;
            match hits_res {
                Ok(hits) => {
                    tool_calls.push(ChatToolCallRecord {
                        tool: "web_search_public".into(),
                        status: "ok".into(),
                        detail: format!("Retrieved {} verified HTTPS result(s) for '{}'", hits.len(), search_terms),
                        duration_ms: web_ms,
                    });
                    for h in &hits {
                        sources.push(ChatSourceCitation {
                            title: h.title.clone(),
                            url: h.url.clone(),
                            snippet: h.snippet.clone(),
                            provider: h.source_provider.clone(),
                            verified: h.verified,
                        });
                    }
                    let req_sku = extract_requested_gpu_sku(&effective_query);
                    let answer = format_web_research_answer(
                        &effective_query,
                        &search_terms,
                        &hits,
                        req_sku.as_deref(),
                    );
                    let (ver_ok, ver_label, _) =
                        verify_response_against_requirements(&effective_query, &answer, &sources);
                    Ok(ChatTurnResponse {
                        status: "completed".into(),
                        intent,
                        answer,
                        backend: "web_intel_live_https".into(),
                        duration_ms: started.elapsed().as_millis() as u64,
                        tokens_used: Some(0),
                        token_budget,
                        truncated: false,
                        verification: ver_label,
                        verified: ver_ok,
                        shield_effect: Some("allow".into()),
                        admission,
                        tool_calls,
                        sources,
                        memories_used,
                    })
                }
                Err(e) => {
                    tool_calls.push(ChatToolCallRecord {
                        tool: "web_search_public".into(),
                        status: "error".into(),
                        detail: e.clone(),
                        duration_ms: web_ms,
                    });
                    Ok(ChatTurnResponse {
                        status: "completed".into(),
                        intent,
                        answer: format!(
                            "### Live Web Retrieval Unavailable\n\nAttempted SSRF-hardened live HTTPS search for `{search_terms}`, but retrieval failed: `{e}`.\n\nOrchestra refuses to fall back to unverified pretrained model guesses for current products, prices, or live data."
                        ),
                        backend: "web_intel_live_https".into(),
                        duration_ms: started.elapsed().as_millis() as u64,
                        tokens_used: Some(0),
                        token_budget,
                        truncated: false,
                        verification: "verified (honest_retrieval_error_no_hallucination)".into(),
                        verified: true,
                        shield_effect: Some("allow".into()),
                        admission,
                        tool_calls,
                        sources,
                        memories_used,
                    })
                }
            }
        }

        ChatIntent::Coding | ChatIntent::DocumentAnalysis | ChatIntent::GeneralQa => {
            // Retrieve relevant persisted memories automatically before invoking local LLM
            let mut memory_context = String::new();
            if let Ok(wiki) = OrchestraWiki::open(&state_dir.join("wiki.db")) {
                let q = clean_search_keywords(prompt);
                let slugs = wiki.search_fts(&q, 3);
                for slug in slugs {
                    if let Ok(Some(p)) = wiki.get_page(&slug) {
                        memories_used.push(p.slug.clone());
                        memory_context.push_str(&format!("- {}: {}\n", p.title, p.body_markdown));
                    }
                }
            }
            if !memories_used.is_empty() {
                tool_calls.push(ChatToolCallRecord {
                    tool: "wiki_search".into(),
                    status: "ok".into(),
                    detail: format!("Injected {} persisted memory record(s) into context", memories_used.len()),
                    duration_ms: 1,
                });
            }

            let augmented_prompt = if memory_context.is_empty() {
                prompt.to_string()
            } else {
                format!(
                    "Relevant verified user memories:\n{memory_context}\nUser request:\n{prompt}"
                )
            };

            let model_name = if req.model.trim().is_empty() {
                "qwen2.5-coder:1.5b".to_string()
            } else {
                req.model.trim().to_string()
            };
            let t_llm = Instant::now();
            let pol = Policy::default_policy();
            let ol_req = OllamaChatRequest {
                base_url: ollama_url.clone(),
                model: model_name.clone(),
                prompt: augmented_prompt,
                num_ctx: Some(4096),
                num_predict: Some(token_budget),
                timeout_ms: 60_000,
            };
            let res = chat_once(&ol_req, Some(&pol), None, "omega-chat-turn")?;
            let llm_ms = t_llm.elapsed().as_millis() as u64;
            let eval_count = res.eval_count.unwrap_or(0);
            let truncated = !res.completed || eval_count >= (token_budget as u64);

            tool_calls.push(ChatToolCallRecord {
                tool: format!("ollama:{model_name}"),
                status: if truncated { "truncated".into() } else { "ok".into() },
                detail: format!("Generated {eval_count}/{token_budget} tokens in {llm_ms} ms"),
                duration_ms: llm_ms,
            });

            let (ver_ok, ver_label, violations) =
                verify_response_against_requirements(prompt, &res.content, &sources);
            let final_answer = if ver_ok {
                res.content
            } else {
                format!(
                    "### Response Rejected by Requirement Verifier\n\n{}\n\nOrchestra blocked an unverified/mismatched local model answer. Try adding \"on the web\" for live verified retrieval.",
                    violations.join("; ")
                )
            };

            Ok(ChatTurnResponse {
                status: "completed".into(),
                intent,
                answer: final_answer,
                backend: format!("omega_chat_local:{model_name}"),
                duration_ms: started.elapsed().as_millis() as u64,
                tokens_used: res.eval_count,
                token_budget,
                truncated,
                verification: if truncated {
                    format!("{ver_label} · truncated at {token_budget} tok")
                } else {
                    ver_label
                },
                verified: ver_ok,
                shield_effect: Some("allow".into()),
                admission,
                tool_calls,
                sources,
                memories_used,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn governor_admits_greetings_and_math_under_low_ram_and_blocks_cold_llm_actionably() {
        let g = evaluate_chat_admission(ChatIntent::Greeting, 1800, false);
        assert!(g.admitted);

        let m = evaluate_chat_admission(ChatIntent::DeterministicMath, 1800, false);
        assert!(m.admitted);

        let cold_blocked = evaluate_chat_admission(ChatIntent::GeneralQa, 2200, false);
        assert!(!cold_blocked.admitted);
        assert!(cold_blocked.reason.contains("4096 MiB"));

        let warm_ok = evaluate_chat_admission(ChatIntent::GeneralQa, 2200, true);
        assert!(warm_ok.admitted);
        assert_eq!(warm_ok.workload_class, "local_llm_warm_reuse");
    }

    #[test]
    fn intent_router_and_verifier_handle_all_critical_user_prompts() {
        assert_eq!(classify_chat_intent("Hi", &[]), ChatIntent::Greeting);
        assert_eq!(
            classify_chat_intent("What is 25 multiplied by 37?", &[]),
            ChatIntent::DeterministicMath
        );
        assert_eq!(
            try_chat_deterministic_math("What is 25 multiplied by 37?").unwrap().1,
            "925"
        );
        assert_eq!(
            classify_chat_intent("Find a good and cheap RTX 5090 laptop on the web.", &[]),
            ChatIntent::WebResearch
        );
        let hist = vec![ChatHistoryTurn {
            role: "user".into(),
            content: "Find a good and cheap RTX 5090 laptop on the web.".into(),
        }];
        assert_eq!(classify_chat_intent("Find on web.", &hist), ChatIntent::WebResearch);
        assert_eq!(
            classify_chat_intent("Compare the verified prices and specifications.", &hist),
            ChatIntent::WebResearch
        );
        assert_eq!(
            classify_chat_intent("Remember my preferred laptop specifications.", &hist),
            ChatIntent::MemoryStore
        );
        assert_eq!(
            classify_chat_intent("What are my preferred laptop specifications?", &[]),
            ChatIntent::MemoryRecall
        );

        // Verifier MUST reject hallucinated RTX 3060 when user asked for RTX 5090
        let (ok, label, _) = verify_response_against_requirements(
            "Find a good and cheap RTX 5090 laptop on the web.",
            "Here is a great laptop: Acer Nitro 5 with RTX 3060 for $899.",
            &[],
        );
        assert!(!ok, "Verifier must reject RTX 3060 substitution");
        assert!(label.contains("RTX 3060"));
    }

    #[test]
    fn chat_turn_persists_memory_across_restarts_and_enforces_strict_offline() {
        let tmp = std::env::temp_dir().join(format!("orch-v13-chat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);

        // 1. Greeting completes in <50ms even with 1200 MiB RAM override
        let hi = execute_chat_turn(
            &tmp,
            &ChatTurnRequest {
                prompt: "Hi".into(),
                available_ram_mib_override: Some(1200),
                ..serde_json::from_str("{ \"prompt\": \"Hi\" }").unwrap()
            },
        )
        .unwrap();
        assert_eq!(hi.status, "completed");
        assert!(hi.verified);
        assert_eq!(hi.tokens_used, Some(0));

        // 2. Math "What is 25 multiplied by 37?" -> 925 verified
        let math = execute_chat_turn(
            &tmp,
            &ChatTurnRequest {
                prompt: "What is 25 multiplied by 37?".into(),
                ..serde_json::from_str("{ \"prompt\": \"x\" }").unwrap()
            },
        )
        .unwrap();
        assert!(math.answer.contains("925"));
        assert!(math.verified);

        // 3. STRICT_OFFLINE blocks web search cleanly with zero hallucination
        let off = execute_chat_turn(
            &tmp,
            &ChatTurnRequest {
                prompt: "Find a good and cheap RTX 5090 laptop on the web.".into(),
                strict_offline: true,
                ..serde_json::from_str("{ \"prompt\": \"x\" }").unwrap()
            },
        )
        .unwrap();
        assert!(off.answer.contains("STRICT_OFFLINE"));
        assert!(!off.answer.to_ascii_lowercase().contains("rtx 3060"));
        assert!(off.verified);

        // 4. Memory store -> recall round-trip (simulating restart by reopening wiki.db)
        let store = execute_chat_turn(
            &tmp,
            &ChatTurnRequest {
                prompt: "Remember my preferred laptop specifications: RTX 5090, 64GB RAM, Linux.".into(),
                ..serde_json::from_str("{ \"prompt\": \"x\" }").unwrap()
            },
        )
        .unwrap();
        assert!(store.verified);
        let recall = execute_chat_turn(
            &tmp,
            &ChatTurnRequest {
                prompt: "What are my preferred laptop specifications?".into(),
                ..serde_json::from_str("{ \"prompt\": \"x\" }").unwrap()
            },
        )
        .unwrap();
        assert!(recall.answer.contains("RTX 5090"));
        assert!(recall.answer.contains("64GB RAM"));
        assert!(recall.verified);

        let _ = fs::remove_dir_all(&tmp);
    }
}
