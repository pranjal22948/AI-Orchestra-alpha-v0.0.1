// SPDX-License-Identifier: Apache-2.0
//! Generation III (Missions 34, 35, 36, 39, 42): Predictive Task Difficulty,
//! 9-Stage Intelligence Cascade (starting with Stage 1 Zero-LLM deterministic
//! solver), Predictive Failure Prevention, and Shadow/Canary Policy Validation.
//!
//! Preserves the First Ideology: agents are not models.
#![allow(dead_code)]

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CascadeStage {
    DeterministicZeroLlm = 1,
    SmallModelDirect = 2,
    SharedModelSingleSpecialist = 3,
    ExpandedReasoningBudget = 4,
    SpecialistSelfReview = 5,
    IndependentVerifier = 6,
    MultiSpecialistTeam = 7,
    StrongerSharedModel = 8,
    DeepMultiStageInvestigation = 9,
}

impl CascadeStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeterministicZeroLlm => "stage1-deterministic-zero-llm",
            Self::SmallModelDirect => "stage2-small-model-direct",
            Self::SharedModelSingleSpecialist => "stage3-shared-model-single-specialist",
            Self::ExpandedReasoningBudget => "stage4-expanded-reasoning-budget",
            Self::SpecialistSelfReview => "stage5-specialist-self-review",
            Self::IndependentVerifier => "stage6-independent-verifier",
            Self::MultiSpecialistTeam => "stage7-multi-specialist-team",
            Self::StrongerSharedModel => "stage8-stronger-shared-model",
            Self::DeepMultiStageInvestigation => "stage9-deep-multi-stage-investigation",
        }
    }

    pub fn next_escalation(self) -> Option<Self> {
        match self {
            Self::DeterministicZeroLlm => Some(Self::SmallModelDirect),
            Self::SmallModelDirect => Some(Self::SharedModelSingleSpecialist),
            Self::SharedModelSingleSpecialist => Some(Self::ExpandedReasoningBudget),
            Self::ExpandedReasoningBudget => Some(Self::SpecialistSelfReview),
            Self::SpecialistSelfReview => Some(Self::IndependentVerifier),
            Self::IndependentVerifier => Some(Self::MultiSpecialistTeam),
            Self::MultiSpecialistTeam => Some(Self::StrongerSharedModel),
            Self::StrongerSharedModel => Some(Self::DeepMultiStageInvestigation),
            Self::DeepMultiStageInvestigation => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExprTok {
    Num(i64),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

fn tokenize_arith(s: &str) -> Option<Vec<ExprTok>> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'+' => {
                out.push(ExprTok::Plus);
                i += 1;
            }
            b'-' => {
                out.push(ExprTok::Minus);
                i += 1;
            }
            b'*' => {
                out.push(ExprTok::Star);
                i += 1;
            }
            b'/' => {
                out.push(ExprTok::Slash);
                i += 1;
            }
            b'(' => {
                out.push(ExprTok::LParen);
                i += 1;
            }
            b')' => {
                out.push(ExprTok::RParen);
                i += 1;
            }
            b'0'..=b'9' => {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let val: i64 = std::str::from_utf8(&bytes[start..i]).ok()?.parse().ok()?;
                out.push(ExprTok::Num(val));
            }
            _ => return None,
        }
    }
    if out.is_empty() {
        return None;
    }
    Some(out)
}

fn parse_expr(toks: &[ExprTok], pos: &mut usize) -> Option<i64> {
    let mut val = parse_term(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            ExprTok::Plus => {
                *pos += 1;
                let rhs = parse_term(toks, pos)?;
                val = val.checked_add(rhs)?;
            }
            ExprTok::Minus => {
                *pos += 1;
                let rhs = parse_term(toks, pos)?;
                val = val.checked_sub(rhs)?;
            }
            _ => break,
        }
    }
    Some(val)
}

fn parse_term(toks: &[ExprTok], pos: &mut usize) -> Option<i64> {
    let mut val = parse_factor(toks, pos)?;
    while *pos < toks.len() {
        match toks[*pos] {
            ExprTok::Star => {
                *pos += 1;
                let rhs = parse_factor(toks, pos)?;
                val = val.checked_mul(rhs)?;
            }
            ExprTok::Slash => {
                *pos += 1;
                let rhs = parse_factor(toks, pos)?;
                if rhs == 0 {
                    return None;
                }
                val = val.checked_div(rhs)?;
            }
            _ => break,
        }
    }
    Some(val)
}

fn parse_factor(toks: &[ExprTok], pos: &mut usize) -> Option<i64> {
    let tok = *toks.get(*pos)?;
    match tok {
        ExprTok::Minus => {
            *pos += 1;
            parse_factor(toks, pos)?.checked_neg()
        }
        ExprTok::Num(n) => {
            *pos += 1;
            Some(n)
        }
        ExprTok::LParen => {
            *pos += 1;
            let val = parse_expr(toks, pos)?;
            if *toks.get(*pos)? != ExprTok::RParen {
                return None;
            }
            *pos += 1;
            Some(val)
        }
        _ => None,
    }
}

fn try_unit_conversion(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!']);
    let rest = trimmed
        .strip_prefix("Convert ")
        .or_else(|| trimmed.strip_prefix("convert "))?;
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() != 4 || !parts[2].eq_ignore_ascii_case("to") {
        return None;
    }
    let val: i64 = parts[0].parse().ok()?;
    let from = parts[1].to_ascii_lowercase();
    let to = parts[3].to_ascii_lowercase();
    let out = match (from.as_str(), to.as_str()) {
        ("gib", "mib") | ("mib", "kib") | ("kib", "bytes") | ("tib", "gib") => {
            val.checked_mul(1024)?
        }
        ("gb", "mb") | ("mb", "kb") | ("tb", "gb") | ("s", "ms") | ("ms", "us") => {
            val.checked_mul(1000)?
        }
        ("mib", "gib") | ("kib", "mib") | ("gib", "tib") => {
            if val % 1024 != 0 {
                return None;
            }
            val / 1024
        }
        ("mb", "gb") | ("kb", "mb") | ("gb", "tb") | ("ms", "s") => {
            if val % 1000 != 0 {
                return None;
            }
            val / 1000
        }
        _ => return None,
    };
    Some(out.to_string())
}

fn try_json_validate(task: &str) -> Option<String> {
    let rest = task
        .trim()
        .strip_prefix("Validate JSON:")
        .or_else(|| task.trim().strip_prefix("validate json:"))?
        .trim();
    if rest.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(rest) {
        Ok(_) => Some("valid_json".to_string()),
        Err(_) => Some("invalid_json".to_string()),
    }
}

fn try_sha256_checksum(task: &str) -> Option<String> {
    let rest = task
        .trim()
        .strip_prefix("SHA256:")
        .or_else(|| task.trim().strip_prefix("sha256:"))?
        .trim();
    if rest.is_empty() {
        return None;
    }
    let digest = Sha256::digest(rest.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Some(hex)
}

fn try_basic_stats(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!']);
    let rest = trimmed
        .strip_prefix("Stats ")
        .or_else(|| trimmed.strip_prefix("stats "))?
        .trim();
    let (op, list_raw) = rest.split_once('[')?;
    let list_inner = list_raw.strip_suffix(']')?;
    let mut nums: Vec<i64> = Vec::new();
    for item in list_inner.split(',') {
        let s = item.trim();
        if s.is_empty() {
            return None;
        }
        nums.push(s.parse::<i64>().ok()?);
    }
    if nums.is_empty() {
        return None;
    }
    let op_l = op.trim().to_ascii_lowercase();
    let val = match op_l.as_str() {
        "sum" => nums.iter().try_fold(0i64, |acc, &x| acc.checked_add(x))?,
        "min" => *nums.iter().min()?,
        "max" => *nums.iter().max()?,
        "mean" => {
            let s = nums.iter().try_fold(0i64, |acc, &x| acc.checked_add(x))?;
            let n = nums.len() as i64;
            if s % n != 0 {
                return None;
            }
            s / n
        }
        "median" => {
            nums.sort_unstable();
            let mid = nums.len() / 2;
            if nums.len() % 2 == 1 {
                nums[mid]
            } else {
                let pair = nums[mid - 1].checked_add(nums[mid])?;
                if pair % 2 != 0 {
                    return None;
                }
                pair / 2
            }
        }
        _ => return None,
    };
    Some(val.to_string())
}

fn try_topo_sort(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!']);
    let rest = trimmed
        .strip_prefix("Topo sort:")
        .or_else(|| trimmed.strip_prefix("topo sort:"))?
        .trim();
    if rest.is_empty() {
        return None;
    }
    let mut nodes: BTreeSet<String> = BTreeSet::new();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    for edge in rest.split(',') {
        let (u_raw, v_raw) = edge.split_once("->")?;
        let u = u_raw.trim().to_string();
        let v = v_raw.trim().to_string();
        if u.is_empty() || v.is_empty() {
            return None;
        }
        nodes.insert(u.clone());
        nodes.insert(v.clone());
        adj.entry(u).or_default().push(v.clone());
        *indeg.entry(v).or_insert(0) += 1;
    }
    let mut q: VecDeque<String> = nodes
        .iter()
        .filter(|n| *indeg.get(*n).unwrap_or(&0) == 0)
        .cloned()
        .collect();
    let mut order: Vec<String> = Vec::with_capacity(nodes.len());
    while let Some(u) = q.pop_front() {
        order.push(u.clone());
        if let Some(nbrs) = adj.get(&u) {
            let mut sorted_nbrs = nbrs.clone();
            sorted_nbrs.sort();
            for v in sorted_nbrs {
                if let Some(d) = indeg.get_mut(&v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(v);
                    }
                }
            }
        }
    }
    if order.len() != nodes.len() {
        return Some("cycle_detected".to_string());
    }
    Some(order.join(","))
}

fn try_memory_budget(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!']);
    let rest = trimmed
        .strip_prefix("Memory budget:")
        .or_else(|| trimmed.strip_prefix("memory budget:"))?
        .trim();
    let mut total: Option<i64> = None;
    let mut used: i64 = 0;
    for tok in rest.split_whitespace() {
        let (k, v_str) = tok.split_once('=')?;
        let v: i64 = v_str.parse().ok()?;
        if v < 0 {
            return None;
        }
        if k.eq_ignore_ascii_case("total") {
            total = Some(v);
        } else {
            used = used.checked_add(v)?;
        }
    }
    let tot = total?;
    let rem = tot.checked_sub(used)?;
    if rem < 0 {
        return Some("insufficient_memory".to_string());
    }
    Some(rem.to_string())
}

/// Stage 1 Zero-LLM Deterministic Solver (Generation IX expanded):
/// Handles checked multi-step integer arithmetic (stripping trailing punctuation),
/// unit conversions, JSON validation, SHA-256 checksums, basic statistics,
/// Kahn's topological sort / cycle detection, and checked memory budgeting.
/// Rejects ambiguous tasks cleanly by returning `None`.
pub fn try_deterministic_solve(task: &str) -> Option<String> {
    if let Some(ans) = try_unit_conversion(task) {
        return Some(ans);
    }
    if let Some(ans) = try_json_validate(task) {
        return Some(ans);
    }
    if let Some(ans) = try_sha256_checksum(task) {
        return Some(ans);
    }
    if let Some(ans) = try_basic_stats(task) {
        return Some(ans);
    }
    if let Some(ans) = try_topo_sort(task) {
        return Some(ans);
    }
    if let Some(ans) = try_memory_budget(task) {
        return Some(ans);
    }
    if let Some(ans) = try_percentage(task) {
        return Some(ans);
    }
    if let Some(ans) = try_fraction_arith(task) {
        return Some(ans);
    }
    let cleaned = task
        .replace("Compute", "")
        .replace("compute", "")
        .replace("Calculate", "")
        .replace("calculate", "")
        .replace("Evaluate", "")
        .replace("evaluate", "")
        .replace("What is", "")
        .replace("what is", "")
        .replace("Reply with ONLY the integer.", "")
        .replace("Reply with just the integer.", "")
        .replace("Reply with ONLY the integer", "")
        .replace("Reply with just the integer", "");
    let expr_str = cleaned.trim().trim_end_matches(['.', '?', '!', ':', ';']);
    let toks = tokenize_arith(expr_str)?;
    let has_op = toks.iter().any(|t| {
        matches!(
            t,
            ExprTok::Plus | ExprTok::Minus | ExprTok::Star | ExprTok::Slash
        )
    });
    if !has_op {
        return None;
    }
    let mut pos = 0;
    let val = parse_expr(&toks, &mut pos)?;
    if pos != toks.len() {
        return None;
    }
    Some(val.to_string())
}

pub fn eval_checked_arith(expr: &str) -> Option<i64> {
    let norm = expr.replace('×', "*").replace('÷', "/").replace('−', "-");
    let toks = tokenize_arith(norm.trim())?;
    let has_op = toks.iter().any(|t| {
        matches!(
            t,
            ExprTok::Plus | ExprTok::Minus | ExprTok::Star | ExprTok::Slash
        )
    });
    if !has_op {
        return None;
    }
    let mut pos = 0;
    let val = parse_expr(&toks, &mut pos)?;
    if pos != toks.len() {
        return None;
    }
    Some(val)
}

#[derive(Clone, Debug)]
pub struct CostBenefitDecision {
    pub should_escalate: bool,
    pub expected_gain: f64,
    pub est_additional_tokens: u64,
    pub stopping_reason: String,
    pub escalation_reason: Option<String>,
}

impl CostBenefitDecision {
    pub fn to_json(&self) -> Value {
        json!({
            "should_escalate": self.should_escalate,
            "expected_gain": (self.expected_gain * 1000.0).round() / 1000.0,
            "est_additional_tokens": self.est_additional_tokens,
            "stopping_reason": self.stopping_reason,
            "escalation_reason": self.escalation_reason
        })
    }
}

/// Generation XI (Sections 12 & 16): Cost-aware escalation & evidence-based early stopping.
pub fn evaluate_escalation_cost_benefit(
    answer_complete: bool,
    objective_validation_passed: bool,
    high_risk_domain: bool,
    remaining_token_budget: u64,
    est_additional_tokens: u64,
    predicted_failure_prob: f64,
) -> CostBenefitDecision {
    if !answer_complete || !objective_validation_passed {
        if remaining_token_budget >= 32 {
            return CostBenefitDecision {
                should_escalate: true,
                expected_gain: 0.45,
                est_additional_tokens: est_additional_tokens.min(remaining_token_budget),
                stopping_reason: "escalating_for_correction".to_string(),
                escalation_reason: Some("objective_validation_or_completeness_failed".to_string()),
            };
        }
        return CostBenefitDecision {
            should_escalate: false,
            expected_gain: 0.0,
            est_additional_tokens: 0,
            stopping_reason: "computational_budget_exhausted".to_string(),
            escalation_reason: None,
        };
    }

    if high_risk_domain
        && predicted_failure_prob >= 0.15
        && remaining_token_budget >= est_additional_tokens.max(32)
    {
        return CostBenefitDecision {
            should_escalate: true,
            expected_gain: predicted_failure_prob,
            est_additional_tokens,
            stopping_reason: "escalating_for_independent_verification".to_string(),
            escalation_reason: Some("high_risk_domain_expected_gain_exceeds_cost".to_string()),
        };
    }

    let stop_reason = if remaining_token_budget < 32 {
        "computational_budget_exhausted"
    } else {
        "objective_validation_passed_low_expected_gain"
    };
    CostBenefitDecision {
        should_escalate: false,
        expected_gain: 0.02,
        est_additional_tokens: 0,
        stopping_reason: stop_reason.to_string(),
        escalation_reason: None,
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

fn parse_signed_fraction(tok: &str) -> Option<(i64, i64)> {
    let (n_str, d_str) = tok.split_once('/')?;
    if d_str.contains('/') {
        return None;
    }
    let n: i64 = n_str.trim().parse().ok()?;
    let d: i64 = d_str.trim().parse().ok()?;
    if d == 0 {
        return None;
    }
    if d < 0 {
        Some((n.checked_neg()?, d.checked_neg()?))
    } else {
        Some((n, d))
    }
}

fn try_percentage(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!', ':', ';']);
    let body = trimmed
        .strip_prefix("Compute ")
        .or_else(|| trimmed.strip_prefix("compute "))
        .or_else(|| trimmed.strip_prefix("Calculate "))
        .or_else(|| trimmed.strip_prefix("calculate "))
        .or_else(|| trimmed.strip_prefix("What is "))
        .or_else(|| trimmed.strip_prefix("what is "))
        .unwrap_or(trimmed)
        .trim();
    let parts: Vec<&str> = body.split_whitespace().collect();
    if parts.len() == 3 && parts[1].eq_ignore_ascii_case("of") {
        let pct_str = parts[0].strip_suffix('%')?;
        let pct: i64 = pct_str.parse().ok()?;
        let base: i64 = parts[2].parse().ok()?;
        let prod = pct.checked_mul(base)?;
        if prod % 100 != 0 {
            return None;
        }
        return Some((prod / 100).to_string());
    }
    if parts.len() == 4
        && (parts[0].eq_ignore_ascii_case("increase") || parts[0].eq_ignore_ascii_case("decrease"))
        && parts[2].eq_ignore_ascii_case("by")
    {
        let base: i64 = parts[1].parse().ok()?;
        let pct_str = parts[3].strip_suffix('%')?;
        let pct: i64 = pct_str.parse().ok()?;
        let prod = base.checked_mul(pct)?;
        if prod % 100 != 0 {
            return None;
        }
        let delta = prod / 100;
        let out = if parts[0].eq_ignore_ascii_case("increase") {
            base.checked_add(delta)?
        } else {
            base.checked_sub(delta)?
        };
        return Some(out.to_string());
    }
    None
}

fn try_fraction_arith(task: &str) -> Option<String> {
    let trimmed = task.trim().trim_end_matches(['.', '?', '!', ':', ';']);
    let body = trimmed
        .strip_prefix("Fraction:")
        .or_else(|| trimmed.strip_prefix("fraction:"))
        .or_else(|| trimmed.strip_prefix("Compute "))
        .or_else(|| trimmed.strip_prefix("compute "))
        .unwrap_or(trimmed)
        .trim();
    let parts: Vec<&str> = body.split_whitespace().collect();
    if parts.len() != 3 || !parts[0].contains('/') || !parts[2].contains('/') {
        return None;
    }
    let (a, b) = parse_signed_fraction(parts[0])?;
    let (c, d) = parse_signed_fraction(parts[2])?;
    let (raw_n, raw_d) = match parts[1] {
        "+" => (
            a.checked_mul(d)?.checked_add(c.checked_mul(b)?)?,
            b.checked_mul(d)?,
        ),
        "-" => (
            a.checked_mul(d)?.checked_sub(c.checked_mul(b)?)?,
            b.checked_mul(d)?,
        ),
        "*" => (a.checked_mul(c)?, b.checked_mul(d)?),
        "/" => {
            if c == 0 {
                return None;
            }
            (a.checked_mul(d)?, b.checked_mul(c)?)
        }
        _ => return None,
    };
    if raw_d == 0 {
        return None;
    }
    let (norm_n, norm_d) = if raw_d < 0 {
        (raw_n.checked_neg()?, raw_d.checked_neg()?)
    } else {
        (raw_n, raw_d)
    };
    let g = gcd_u64(norm_n.unsigned_abs(), norm_d.unsigned_abs()) as i64;
    let rn = norm_n / g;
    let rd = norm_d / g;
    if rd == 1 {
        Some(rn.to_string())
    } else {
        Some(format!("{rn}/{rd}"))
    }
}

#[derive(Clone, Debug)]
pub struct PredictiveEstimate {
    pub initial_stage: CascadeStage,
    pub deterministic_answer: Option<String>,
    pub predicted_completion_tokens: u64,
    pub predicted_latency_ms: u64,
    pub predicted_failure_prob: f64,
    pub uncertainty: f64,
    pub llm_calls_avoided: u32,
}

impl PredictiveEstimate {
    pub fn to_json(&self) -> Value {
        json!({
            "initial_stage": self.initial_stage.as_str(),
            "stage_number": self.initial_stage as u8,
            "deterministic_answer": self.deterministic_answer,
            "predicted_completion_tokens": self.predicted_completion_tokens,
            "predicted_latency_ms": self.predicted_latency_ms,
            "predicted_failure_prob": (self.predicted_failure_prob * 1000.0).round() / 1000.0,
            "uncertainty": (self.uncertainty * 1000.0).round() / 1000.0,
            "llm_calls_avoided": self.llm_calls_avoided,
            "first_ideology_shared_model": true
        })
    }
}

pub fn predict_and_cascade(task: &str) -> PredictiveEstimate {
    if let Some(ans) = try_deterministic_solve(task) {
        return PredictiveEstimate {
            initial_stage: CascadeStage::DeterministicZeroLlm,
            deterministic_answer: Some(ans),
            predicted_completion_tokens: 0,
            predicted_latency_ms: 1,
            predicted_failure_prob: 0.0,
            uncertainty: 0.0,
            llm_calls_avoided: 1,
        };
    }
    let low = task.to_lowercase();
    let words = task.split_whitespace().count();
    let is_security_or_dag = low.contains("security")
        || low.contains("deadlock")
        || low.contains("audit")
        || low.contains("sandbox")
        || low.contains("dag");
    let is_code_or_debug = low.contains("rust")
        || low.contains("python")
        || low.contains("bug")
        || low.contains("trace")
        || low.contains("fix");

    if is_security_or_dag {
        PredictiveEstimate {
            initial_stage: CascadeStage::IndependentVerifier,
            deterministic_answer: None,
            predicted_completion_tokens: 380,
            predicted_latency_ms: 6800,
            predicted_failure_prob: 0.18,
            uncertainty: 0.14,
            llm_calls_avoided: 0,
        }
    } else if is_code_or_debug || words > 25 {
        PredictiveEstimate {
            initial_stage: CascadeStage::SharedModelSingleSpecialist,
            deterministic_answer: None,
            predicted_completion_tokens: 220,
            predicted_latency_ms: 3900,
            predicted_failure_prob: 0.14,
            uncertainty: 0.12,
            llm_calls_avoided: 0,
        }
    } else {
        PredictiveEstimate {
            initial_stage: CascadeStage::SmallModelDirect,
            deterministic_answer: None,
            predicted_completion_tokens: 64,
            predicted_latency_ms: 850,
            predicted_failure_prob: 0.08,
            uncertainty: 0.10,
            llm_calls_avoided: 0,
        }
    }
}

/// Mission 39: Predictive failure prevention from resource trends before OOM/thermal trip.
pub fn preventive_action(
    vram_free_mib: u64,
    ram_avail_mib: u64,
    gpu_temp_c: Option<u64>,
    temp_delta_c: i64,
    queue_depth: usize,
) -> Value {
    let mut actions: Vec<&'static str> = Vec::new();
    let mut risk = "low";
    if vram_free_mib < 1536 {
        actions.push("reduce_concurrency_and_defer_new_admissions");
        risk = "high";
    }
    if ram_avail_mib < 4096 {
        actions.push("unload_idle_model_and_preserve_checkpoints");
        risk = "high";
    }
    if gpu_temp_c.unwrap_or(0) >= 78 && temp_delta_c >= 3 {
        actions.push("preemptive_thermal_throttle_before_85c_limit");
        if risk == "low" {
            risk = "elevated";
        }
    }
    if queue_depth > 8 {
        actions.push("apply_admission_backpressure");
        if risk == "low" {
            risk = "elevated";
        }
    }
    json!({
        "predicted_risk": risk,
        "preventive_actions": actions,
        "physical_safety_guards_authoritative": true
    })
}

#[derive(Clone, Debug)]
pub struct PolicyMetrics {
    pub accuracy: f64,
    pub correct_tasks_per_sec: f64,
    pub failure_rate: f64,
    pub sample_count: usize,
}

/// Mission 42: Shadow/Canary validation gate comparing production vs candidate policy.
pub fn evaluate_canary_promotion(prod: &PolicyMetrics, cand: &PolicyMetrics) -> Value {
    let enough_samples = cand.sample_count >= 16;
    let no_acc_regression = cand.accuracy + 0.01 >= prod.accuracy;
    let no_fail_regression = cand.failure_rate <= prod.failure_rate + 0.01;
    let measurable_gain = cand.accuracy > prod.accuracy + 0.02
        || cand.correct_tasks_per_sec > prod.correct_tasks_per_sec * 1.05;

    let promote = enough_samples && no_acc_regression && no_fail_regression && measurable_gain;
    let decision = if !enough_samples {
        "hold_insufficient_canary_samples"
    } else if !no_acc_regression || !no_fail_regression {
        "rollback_candidate_regression_detected"
    } else if promote {
        "promote_candidate_to_production"
    } else {
        "keep_production_no_material_gain"
    };

    json!({
        "decision": decision,
        "promote": promote,
        "production_accuracy": prod.accuracy,
        "candidate_accuracy": cand.accuracy,
        "production_tasks_per_sec": prod.correct_tasks_per_sec,
        "candidate_tasks_per_sec": cand.correct_tasks_per_sec,
        "canary_samples": cand.sample_count
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage1_zero_llm_solves_trivial_arithmetic_deterministically() {
        let est = predict_and_cascade("Compute 42 * 13");
        assert_eq!(est.initial_stage, CascadeStage::DeterministicZeroLlm);
        assert_eq!(est.deterministic_answer.as_deref(), Some("546"));
        assert_eq!(est.llm_calls_avoided, 1);
    }

    #[test]
    fn security_task_starts_at_independent_verifier_and_escalates() {
        let est = predict_and_cascade("Audit sandbox security and fix deadlock");
        assert_eq!(est.initial_stage, CascadeStage::IndependentVerifier);
        assert_eq!(
            est.initial_stage.next_escalation(),
            Some(CascadeStage::MultiSpecialistTeam)
        );
    }

    #[test]
    fn canary_validation_promotes_gains_and_rolls_back_regressions() {
        let prod = PolicyMetrics {
            accuracy: 0.80,
            correct_tasks_per_sec: 0.20,
            failure_rate: 0.05,
            sample_count: 32,
        };
        let better = PolicyMetrics {
            accuracy: 0.85,
            correct_tasks_per_sec: 0.24,
            failure_rate: 0.03,
            sample_count: 32,
        };
        let worse = PolicyMetrics {
            accuracy: 0.72,
            correct_tasks_per_sec: 0.30,
            failure_rate: 0.05,
            sample_count: 32,
        };
        assert!(evaluate_canary_promotion(&prod, &better)["promote"]
            .as_bool()
            .unwrap());
        assert_eq!(
            evaluate_canary_promotion(&prod, &worse)["decision"],
            "rollback_candidate_regression_detected"
        );
    }

    #[test]
    fn multistep_resource_arithmetic_and_safety_guards() {
        assert_eq!(
            try_deterministic_solve("Compute 16384 - 2048 - 1536 - 512 - 1024").as_deref(),
            Some("11264")
        );
        assert_eq!(
            try_deterministic_solve("Calculate 4 * (768 + 128)").as_deref(),
            Some("3584")
        );
        assert_eq!(
            try_deterministic_solve("Evaluate (32768 - 6144 - 1024) / 256").as_deref(),
            Some("100")
        );
        assert_eq!(try_deterministic_solve("Compute 1 / 0"), None);
        assert_eq!(
            try_deterministic_solve("Compute 9999999999999999999 * 999999999999999"),
            None
        );
        assert_eq!(try_deterministic_solve("42"), None);
    }

    #[test]
    fn gen9_expanded_deterministic_solvers_and_ambiguity_rejection() {
        // Trailing period before "Reply with ONLY the integer." (exact L4 fix!)
        assert_eq!(
            try_deterministic_solve(
                "Compute 16384 - 2048 - 1536 - 512 - 1024. Reply with ONLY the integer."
            )
            .as_deref(),
            Some("11264")
        );
        // Unit conversions
        assert_eq!(
            try_deterministic_solve("Convert 16 GiB to MiB").as_deref(),
            Some("16384")
        );
        assert_eq!(
            try_deterministic_solve("Convert 2048 MiB to GiB").as_deref(),
            Some("2")
        );
        assert_eq!(try_deterministic_solve("Convert 1500 MiB to GiB"), None);
        // JSON validation
        assert_eq!(
            try_deterministic_solve(r#"Validate JSON: {"admitted": true, "slots": 4}"#).as_deref(),
            Some("valid_json")
        );
        assert_eq!(
            try_deterministic_solve(r#"Validate JSON: {"admitted": }"#).as_deref(),
            Some("invalid_json")
        );
        // SHA-256 checksum
        assert_eq!(
            try_deterministic_solve("SHA256: orchestra").as_deref(),
            Some("613ad991bf2b5079e8180bf1719fbd8e5c92d5991fad484345230514afff685c")
        );
        // Basic statistics
        assert_eq!(
            try_deterministic_solve("Stats sum [10, 20, 30]").as_deref(),
            Some("60")
        );
        assert_eq!(
            try_deterministic_solve("Stats median [9, 1, 5, 3, 7]").as_deref(),
            Some("5")
        );
        // Topological sort & cycle detection
        assert_eq!(
            try_deterministic_solve("Topo sort: A->B, B->C, A->C").as_deref(),
            Some("A,B,C")
        );
        assert_eq!(
            try_deterministic_solve("Topo sort: A->B, B->A").as_deref(),
            Some("cycle_detected")
        );
        // Memory budgeting
        assert_eq!(
            try_deterministic_solve(
                "Memory budget: total=16384 reserve=2048 kv=1536 compute=512 base=1024"
            )
            .as_deref(),
            Some("11264")
        );
        assert_eq!(
            try_deterministic_solve("Memory budget: total=4096 reserve=6144").as_deref(),
            Some("insufficient_memory")
        );
        // Ambiguous natural language MUST return None
        assert_eq!(
            try_deterministic_solve("Explain why mutex guards should not be held across recv()"),
            None
        );
    }

    #[test]
    fn gen10_deterministic_solver_adversarial_safety_matrix() {
        // Operator precedence & negative numbers
        assert_eq!(
            try_deterministic_solve("Compute 2 + 3 * 4").as_deref(),
            Some("14")
        );
        assert_eq!(
            try_deterministic_solve("Compute -10 + 25 * 2").as_deref(),
            Some("40")
        );
        // Overflow & division by zero strictly rejected
        assert_eq!(
            try_deterministic_solve("Compute 9223372036854775807 + 1"),
            None
        );
        assert_eq!(try_deterministic_solve("Compute 100 / (5 - 5)"), None);
        // Malformed expressions strictly rejected
        assert_eq!(try_deterministic_solve("Compute (1 + 2"), None);
        assert_eq!(try_deterministic_solve("Compute 1 + * 2"), None);
        // Incompatible / invalid unit conversions strictly rejected
        assert_eq!(try_deterministic_solve("Convert 16 GiB to ms"), None);
        assert_eq!(try_deterministic_solve("Convert abc GiB to MiB"), None);
        // Missing graph nodes / malformed edges strictly rejected
        assert_eq!(try_deterministic_solve("Topo sort: A->"), None);
        assert_eq!(try_deterministic_solve("Topo sort: ->B"), None);
        // Invalid memory calculations strictly rejected
        assert_eq!(
            try_deterministic_solve("Memory budget: total=16384 reserve=-500"),
            None
        );
        assert_eq!(try_deterministic_solve("Memory budget: reserve=2048"), None);
    }

    #[test]
    fn gen11_percentages_fractions_and_cost_benefit_early_stopping() {
        // Checked percentages
        assert_eq!(
            try_deterministic_solve("Compute 15% of 200").as_deref(),
            Some("30")
        );
        assert_eq!(
            try_deterministic_solve("Increase 80 by 25%").as_deref(),
            Some("100")
        );
        assert_eq!(
            try_deterministic_solve("Decrease 200 by 15%").as_deref(),
            Some("170")
        );
        // Non-exact percentage or overflow rejected
        assert_eq!(try_deterministic_solve("Compute 15% of 13"), None);
        assert_eq!(
            try_deterministic_solve("Compute 9223372036854775807% of 200"),
            None
        );

        // Checked exact fractions
        assert_eq!(
            try_deterministic_solve("Fraction: 3/4 + 1/8").as_deref(),
            Some("7/8")
        );
        assert_eq!(
            try_deterministic_solve("Compute 2/3 * 3/4").as_deref(),
            Some("1/2")
        );
        assert_eq!(
            try_deterministic_solve("Fraction: 3/4 / 1/4").as_deref(),
            Some("3")
        );
        assert_eq!(try_deterministic_solve("Fraction: 3/0 + 1/2"), None);
        assert_eq!(try_deterministic_solve("Fraction: 3/4 / 0/5"), None);

        // Cost-aware early stopping
        let stop = evaluate_escalation_cost_benefit(true, true, false, 128, 64, 0.08);
        assert!(!stop.should_escalate);
        assert_eq!(
            stop.stopping_reason,
            "objective_validation_passed_low_expected_gain"
        );
        let esc_fail = evaluate_escalation_cost_benefit(true, false, false, 128, 64, 0.08);
        assert!(esc_fail.should_escalate);
        assert_eq!(
            esc_fail.escalation_reason.as_deref(),
            Some("objective_validation_or_completeness_failed")
        );
        let esc_risk = evaluate_escalation_cost_benefit(true, true, true, 128, 64, 0.18);
        assert!(esc_risk.should_escalate);
        let budget_out = evaluate_escalation_cost_benefit(false, false, true, 16, 64, 0.45);
        assert!(!budget_out.should_escalate);
        assert_eq!(budget_out.stopping_reason, "computational_budget_exhausted");
    }
}
