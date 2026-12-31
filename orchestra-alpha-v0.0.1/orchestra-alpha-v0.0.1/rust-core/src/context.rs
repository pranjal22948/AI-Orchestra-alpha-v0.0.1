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
