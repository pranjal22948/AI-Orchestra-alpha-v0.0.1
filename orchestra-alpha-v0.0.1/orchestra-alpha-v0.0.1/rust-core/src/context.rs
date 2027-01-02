// SPDX-License-Identifier: Apache-2.0
//! Generation II (v0.0.3): Advanced Context Intelligence.
//!
//! Separates trusted instructions and verified facts from retrieved evidence
//! and untrusted model outputs, deduplicates shared prefixes, compresses
//! verbose intermediate outputs under token budgets, and tracks KV-cache
//! token savings without silently discarding trusted instructions.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustTier {
    TrustedInstruction,
    VerifiedFact,
    RetrievedEvidence,
    UntrustedOutput,
}

impl TrustTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrustedInstruction => "trusted-instruction",
            Self::VerifiedFact => "verified-fact",
            Self::RetrievedEvidence => "retrieved-evidence",
            Self::UntrustedOutput => "untrusted-output",
        }
    }

    pub fn must_retain(self) -> bool {
        matches!(self, Self::TrustedInstruction | Self::VerifiedFact)
    }
}

#[derive(Clone, Debug)]
pub struct ContextSegment {
    pub label: String,
    pub tier: TrustTier,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct CompressedContext {
    pub segments: Vec<ContextSegment>,
    pub original_tokens_est: usize,
    pub final_tokens_est: usize,
    pub deduplicated_segments: usize,
    pub evicted_untrusted_segments: usize,
}

impl CompressedContext {
    pub fn savings_pct(&self) -> f64 {
        if self.original_tokens_est == 0 {
            return 0.0;
        }
        let saved = self
            .original_tokens_est
            .saturating_sub(self.final_tokens_est);
        ((saved as f64 / self.original_tokens_est as f64) * 1000.0).round() / 10.0
    }

    pub fn to_json(&self) -> Value {
        json!({
            "original_tokens_est": self.original_tokens_est,
            "final_tokens_est": self.final_tokens_est,
            "token_savings_pct": self.savings_pct(),
            "deduplicated_segments": self.deduplicated_segments,
            "evicted_untrusted_segments": self.evicted_untrusted_segments,
            "retained_segment_count": self.segments.len(),
            "trusted_segments_preserved": self.segments.iter().filter(|s| s.tier.must_retain()).count()
        })
    }
}

pub fn estimate_tokens(text: &str) -> usize {
    text.split_whitespace().count().max(1) * 4 / 3
}

fn compact_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Deduplicates repeated segments and compresses/evicts only non-trusted
/// segments when total estimated tokens exceed `budget_tokens`.
pub fn pack_context(input: &[ContextSegment], budget_tokens: usize) -> CompressedContext {
    let original_tokens_est: usize = input.iter().map(|s| estimate_tokens(&s.text)).sum();
    let mut seen: HashSet<String> = HashSet::new();
    let mut deduped: Vec<ContextSegment> = Vec::new();
    let mut deduplicated_segments = 0usize;

    for seg in input {
        let norm = compact_whitespace(&seg.text);
        let key = format!("{}:{}", seg.tier.as_str(), norm);
        if seen.insert(key) {
            deduped.push(ContextSegment {
                label: seg.label.clone(),
                tier: seg.tier,
                text: norm,
            });
        } else {
            deduplicated_segments += 1;
        }
    }

    let mut total: usize = deduped.iter().map(|s| estimate_tokens(&s.text)).sum();
    let mut evicted_untrusted_segments = 0usize;

    // First evict verbose untrusted outputs (oldest first), never trusted instructions or verified facts
    let mut i = 0;
    while total > budget_tokens && i < deduped.len() {
        if !deduped[i].tier.must_retain() {
            total = total.saturating_sub(estimate_tokens(&deduped[i].text));
            deduped.remove(i);
            evicted_untrusted_segments += 1;
        } else {
            i += 1;
        }
    }

    CompressedContext {
        segments: deduped,
        original_tokens_est,
        final_tokens_est: total,
        deduplicated_segments,
        evicted_untrusted_segments,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_context_deduplicates_and_never_evicts_trusted_instructions() {
        let segs = vec![
            ContextSegment {
                label: "sys".into(),
                tier: TrustTier::TrustedInstruction,
                text: "Preserve First Ideology and verify all outputs.".into(),
            },
            ContextSegment {
                label: "dup".into(),
                tier: TrustTier::RetrievedEvidence,
                text: "Duplicate prefix content repeated across specialists.".into(),
            },
            ContextSegment {
                label: "dup2".into(),
                tier: TrustTier::RetrievedEvidence,
                text: "Duplicate prefix content repeated across specialists.".into(),
            },
            ContextSegment {
                label: "noisy".into(),
                tier: TrustTier::UntrustedOutput,
                text: "verbose ".repeat(200),
            },
        ];
        let packed = pack_context(&segs, 40);
        assert_eq!(packed.deduplicated_segments, 1);
        assert!(packed.evicted_untrusted_segments >= 1);
        assert!(packed
            .segments
            .iter()
            .any(|s| s.tier == TrustTier::TrustedInstruction));
        assert!(packed.savings_pct() > 50.0);
    }

    #[test]
    fn tree_sitter_rust_repo_map_extracts_symbols_and_reduces_context_tokens() {
        let sample = r#"
pub struct GovernorBudget {
    pub ram_floor_mib: u64,
}

impl GovernorBudget {
    pub fn admit(&self, required_mib: u64, available_mib: u64) -> bool {
        let mut guard = 0u64;
        for i in 0..10 {
            guard += i;
        }
        let _ = guard;
        available_mib.saturating_sub(required_mib) >= self.ram_floor_mib
    }
}

pub enum BackendTier {
    LocalCpu,
    BlackwellGpu,
}

pub fn compute_token_budget(context_len: usize) -> usize {
    let base = context_len / 2;
    let extra = base + 128;
    extra.min(context_len)
}
"#;
        let rep = extract_rust_ast_repo_map(&[("governor.rs", sample)]).unwrap();
        let syms = rep["files"][0]["symbols"].as_array().unwrap();
        let names: Vec<&str> = syms.iter().filter_map(|s| s["name"].as_str()).collect();
        assert!(names.contains(&"GovernorBudget"));
        assert!(names.contains(&"admit"));
        assert!(names.contains(&"BackendTier"));
        assert!(names.contains(&"compute_token_budget"));
        assert!(
            rep["token_savings_pct"].as_f64().unwrap_or(0.0) > 40.0,
            "expected >40% token savings, got {}",
            rep["token_savings_pct"]
        );
    }
}

/// Phase B/C Batch 4: Native `tree-sitter` (`0.26.13`) + `tree-sitter-rust` (`0.24.2`)
/// AST symbol extractor & Aider-style RepoMap builder. Extracts functions, structs,
/// enums, and traits with line numbers while dramatically reducing context tokens
/// compared to naive full-file inclusion.
pub fn extract_rust_ast_repo_map(files: &[(&str, &str)]) -> Result<Value, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .map_err(|e| format!("failed to load tree-sitter-rust language: {e}"))?;

    let mut original_tokens = 0usize;
    let mut map_lines: Vec<String> = Vec::new();
    let mut file_reports: Vec<Value> = Vec::new();

    for (path, src) in files {
        original_tokens += estimate_tokens(src);
        let tree = parser
            .parse(src, None)
            .ok_or_else(|| format!("tree-sitter failed to parse {path}"))?;
        let mut symbols: Vec<Value> = Vec::new();
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            let kind = node.kind();
            if matches!(
                kind,
                "function_item" | "struct_item" | "enum_item" | "trait_item"
            ) {
                if let Some(name_node) = node.child_by_field_name("name") {
                    if let Ok(name) = name_node.utf8_text(src.as_bytes()) {
                        let line = node.start_position().row + 1;
                        symbols.push(json!({
                            "kind": kind,
                            "name": name,
                            "line": line
                        }));
                        map_lines.push(format!("{path}:{line} {kind} {name}"));
                    }
                }
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                stack.push(child);
            }
        }
        file_reports.push(json!({
            "path": path,
            "symbol_count": symbols.len(),
            "symbols": symbols
        }));
    }

    let repo_map = map_lines.join("\n");
    let map_tokens = estimate_tokens(&repo_map);
    let savings_pct = if original_tokens == 0 {
        0.0
    } else {
        let saved = original_tokens.saturating_sub(map_tokens);
        ((saved as f64 / original_tokens as f64) * 1000.0).round() / 10.0
    };

    Ok(json!({
        "engine": "tree-sitter/0.26.13+tree-sitter-rust/0.24.2",
        "original_tokens_est": original_tokens,
        "repo_map_tokens_est": map_tokens,
        "token_savings_pct": savings_pct,
        "repo_map": repo_map,
        "files": file_reports
    }))
}

// ============================================================================
// V18.3 Phase 3 — GBrain-Adapted Multi-Turn Context Folding & Turn Budgeting
// Upstream reference: https://github.com/garrytan/gbrain (MIT, commit 2585a7f6)
//   src/core/context/folding.ts, src/core/context/turn-context.ts
// Adapted for Orchestra Rust Core: NEVER discards TrustedInstruction or
// VerifiedFact segments during multi-turn compaction or agent handoffs.
// ============================================================================

#[derive(Clone, Debug)]
pub struct TurnBudget {
    pub max_total_tokens: usize,
    pub reserved_constraint_tokens: usize,
    pub max_recent_turns: usize,
}

#[derive(Clone, Debug)]
pub struct ConversationTurn {
    pub turn_index: usize,
    pub role: String,
    pub tier: TrustTier,
    pub content: String,
    pub verified_evidence: bool,
}

#[derive(Clone, Debug)]
pub struct FoldedTurnContext {
    pub preserved_constraints: Vec<ConversationTurn>,
    pub folded_summary: Option<String>,
    pub active_turns: Vec<ConversationTurn>,
    pub original_tokens_est: usize,
    pub final_tokens_est: usize,
    pub folded_turn_count: usize,
    pub duplicate_turns_dropped: usize,
}

impl FoldedTurnContext {
    pub fn savings_pct(&self) -> f64 {
        if self.original_tokens_est == 0 {
            return 0.0;
        }
        let saved = self.original_tokens_est.saturating_sub(self.final_tokens_est);
        ((saved as f64 / self.original_tokens_est as f64) * 1000.0).round() / 10.0
    }
}

/// Folds long multi-turn conversations under `budget` while strictly preserving
/// all `TrustedInstruction` / `VerifiedFact` / `verified_evidence` turns.
pub fn fold_multi_turn_context(
    turns: &[ConversationTurn],
    budget: &TurnBudget,
) -> FoldedTurnContext {
    let original_tokens_est: usize = turns.iter().map(|t| estimate_tokens(&t.content)).sum();
    let mut seen: HashSet<String> = HashSet::new();
    let mut deduped: Vec<ConversationTurn> = Vec::with_capacity(turns.len());
    let mut duplicate_turns_dropped = 0usize;

    for t in turns {
        let norm = compact_whitespace(&t.content);
        let key = format!("{}:{}:{}", t.role, t.tier.as_str(), norm);
        if seen.insert(key) {
            let mut copy = t.clone();
            copy.content = norm;
            deduped.push(copy);
        } else {
            duplicate_turns_dropped = duplicate_turns_dropped.saturating_add(1);
        }
    }

    let mut preserved_constraints = Vec::new();
    let mut foldable = Vec::new();
    for t in deduped {
        if t.tier.must_retain() || t.verified_evidence {
            preserved_constraints.push(t);
        } else {
            foldable.push(t);
        }
    }

    let keep_recent = budget.max_recent_turns.max(1);
    let split_at = foldable.len().saturating_sub(keep_recent);
    let older = &foldable[..split_at];
    let mut active_turns = foldable[split_at..].to_vec();

    let mut folded_turn_count = older.len();
    let mut summary_lines: Vec<String> = older
        .iter()
        .map(|t| {
            let snippet: String = t.content.chars().take(96).collect();
            format!("[t{}:{}] {}", t.turn_index, t.role, snippet)
        })
        .collect();

    // Enforce adaptive token budget by folding oldest active turns if still over budget.
    let constraint_tokens: usize = preserved_constraints
        .iter()
        .map(|t| estimate_tokens(&t.content))
        .sum();
    let remaining_budget = budget
        .max_total_tokens
        .saturating_sub(constraint_tokens.max(budget.reserved_constraint_tokens));

    while active_turns.len() > 1 {
        let active_tok: usize = active_turns.iter().map(|t| estimate_tokens(&t.content)).sum();
        if active_tok <= remaining_budget {
            break;
        }
        let evicted = active_turns.remove(0);
        let snippet: String = evicted.content.chars().take(72).collect();
        summary_lines.push(format!("[t{}:{}] {}", evicted.turn_index, evicted.role, snippet));
        folded_turn_count = folded_turn_count.saturating_add(1);
    }

    let folded_summary = if summary_lines.is_empty() {
        None
    } else {
        let joined = format!("FOLDED_HISTORY({} turns): {}", folded_turn_count, summary_lines.join(" | "));
        Some(joined.chars().take(640).collect())
    };

    let summary_tok = folded_summary.as_deref().map(estimate_tokens).unwrap_or(0);
    let active_tok: usize = active_turns.iter().map(|t| estimate_tokens(&t.content)).sum();
    let final_tokens_est = constraint_tokens
        .saturating_add(summary_tok)
        .saturating_add(active_tok);

    FoldedTurnContext {
        preserved_constraints,
        folded_summary,
        active_turns,
        original_tokens_est,
        final_tokens_est,
        folded_turn_count,
        duplicate_turns_dropped,
    }
}

/// Builds a compact, security-preserving handoff packet for downstream specialist agents.
pub fn build_context_aware_handoff(
    objective: &str,
    turns: &[ConversationTurn],
    budget_tokens: usize,
) -> Value {
    let folded = fold_multi_turn_context(
        turns,
        &TurnBudget {
            max_total_tokens: budget_tokens,
            reserved_constraint_tokens: budget_tokens / 4,
            max_recent_turns: 3,
        },
    );
    json!({
        "objective": compact_whitespace(objective),
        "preserved_constraints": folded.preserved_constraints.iter().map(|t| t.content.clone()).collect::<Vec<_>>(),
        "folded_summary": folded.folded_summary,
        "recent_turns": folded.active_turns.iter().map(|t| json!({"turn": t.turn_index, "role": t.role, "content": t.content})).collect::<Vec<_>>(),
        "original_tokens_est": folded.original_tokens_est,
        "final_tokens_est": folded.final_tokens_est,
        "token_savings_pct": folded.savings_pct(),
        "folded_turn_count": folded.folded_turn_count,
        "duplicate_turns_dropped": folded.duplicate_turns_dropped,
    })
}

#[cfg(test)]
mod v18_3_gbrain_context_tests {
    use super::*;

    #[test]
    fn fold_multi_turn_context_preserves_security_constraints_and_saves_tokens() {
        let mut turns = vec![
            ConversationTurn {
                turn_index: 0,
                role: "system".into(),
                tier: TrustTier::TrustedInstruction,
                content: "STRICT_OFFLINE=true; never transmit private data or bypass Cedar.".into(),
                verified_evidence: true,
            },
            ConversationTurn {
                turn_index: 1,
                role: "verifier".into(),
                tier: TrustTier::VerifiedFact,
                content: "Verified SHA-256 of frozen dataset matches 83b1c338.".into(),
                verified_evidence: true,
            },
        ];
        for i in 2..14 {
            turns.push(ConversationTurn {
                turn_index: i,
                role: "assistant".into(),
                tier: TrustTier::UntrustedOutput,
                content: format!("Verbose intermediate reasoning trace step {i} with repeated diagnostics and filler tokens across multiple clauses to simulate long conversation history."),
                verified_evidence: false,
            });
        }
        // Add an exact duplicate turn
        turns.push(turns[2].clone());

        let folded = fold_multi_turn_context(
            &turns,
            &TurnBudget {
                max_total_tokens: 180,
                reserved_constraint_tokens: 40,
                max_recent_turns: 2,
            },
        );
        assert_eq!(folded.preserved_constraints.len(), 2);
        assert!(folded.preserved_constraints[0].content.contains("STRICT_OFFLINE=true"));
        assert!(folded.duplicate_turns_dropped >= 1);
        assert!(folded.folded_turn_count >= 9);
        assert!(folded.savings_pct() >= 30.0, "expected >=30% token savings, got {}%", folded.savings_pct());
        let handoff = build_context_aware_handoff("Verify module", &turns, 180);
        assert_eq!(handoff["preserved_constraints"].as_array().unwrap().len(), 2);
    }
}
