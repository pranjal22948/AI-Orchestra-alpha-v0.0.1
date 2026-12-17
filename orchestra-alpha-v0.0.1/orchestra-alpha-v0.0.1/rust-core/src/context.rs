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
}
