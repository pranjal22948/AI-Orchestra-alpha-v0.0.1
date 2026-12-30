// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra Omega Infinity — SSRF-Hardened Web Intelligence Engine,
//! Persistent Evidence Graph & Source Verification (Wave 6 Vertical Slice).
//!
//! Security & Epistemic Guarantees:
//! - Fail-closed SSRF guard: HTTPS only, blocks loopback, RFC1918 private IPs,
//!   link-local / cloud metadata (`169.254.169.254`), and `STRICT_OFFLINE` mode.
//! - All retrieved web content is tagged `untrusted_external_evidence` and never
//!   promoted into trusted instructions or execution authority.
//! - Syndicated copies (identical SHA-256 content hash or same canonical domain)
//!   are NEVER counted as independent corroboration.
//! - Conflicting stances across independent sources are explicitly recorded as
//!   `unresolved_contradiction`.
#![allow(dead_code)]

use orchestra_protocol::ExecutionMode;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;
use std::process::Command;

pub const MAX_RESEARCH_BODY_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClaimClassification {
    VerifiedFact,
    ReportedClaim,
    Inference,
    UnresolvedContradiction,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResearchSourceRecord {
    pub url: String,
    pub canonical_domain: String,
    pub retrieved_at_ms: u64,
    pub content_sha256: String,
    pub extracted_text: String,
    pub trust_tier: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtractedClaim {
    pub topic: String,
    pub statement: String,
    pub stance: String, // "supports" | "refutes" | "neutral"
    pub source_url: String,
    pub canonical_domain: String,
    pub content_sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationSynthesis {
    pub topic: String,
    pub classification: ClaimClassification,
    pub independent_supporting_domains: usize,
    pub independent_refuting_domains: usize,
    pub syndicated_duplicates_ignored: usize,
    pub citations: Vec<String>,
}

fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ip(IpAddr::V4(mapped));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Resolves DNS and verifies every returned IPv4/IPv6 destination is public
/// (protects against DNS rebinding and IPv4-mapped IPv6 bypasses).
pub fn validate_resolved_destination(host: &str) -> Result<Vec<IpAddr>, String> {
    let addrs: Vec<IpAddr> = (host, 443)
        .to_socket_addrs()
        .map_err(|e| format!("DNS resolution failed for '{}': {}", host, e))?
        .map(|sa| sa.ip())
        .collect();
    if addrs.is_empty() {
        return Err(format!("DNS resolution returned no addresses for '{}'", host));
    }
    for ip in &addrs {
        if is_blocked_ip(*ip) {
            return Err(format!("SSRF/DNS-rebinding blocked: '{}' resolved to non-public IP {}", host, ip));
        }
    }
    Ok(addrs)
}

/// Performs a live, SSRF-hardened, DNS-pinned HTTPS GET with strict byte,
/// redirect, and timeout caps, returning clean extracted text tagged untrusted.
/// Pinning the validated public IP via `--resolve` eliminates DNS-rebinding TOCTOU.
pub fn fetch_and_extract_live_https(
    url: &str,
    mode: ExecutionMode,
) -> Result<(String, String), String> {
    let host = validate_research_url(url, mode)?;
    let resolved = validate_resolved_destination(&host)?;
    let pinned_ip = resolved
        .iter()
        .find(|ip| ip.is_ipv4())
        .copied()
        .unwrap_or(resolved[0]);
    let resolve_arg = match pinned_ip {
        IpAddr::V4(v4) => format!("{}:443:{}", host, v4),
        IpAddr::V6(v6) => format!("{}:443:[{}]", host, v6),
    };
    let out = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--max-time",
            "12",
            "--max-filesize",
            &MAX_RESEARCH_BODY_BYTES.to_string(),
            "--user-agent",
            "AI-Orchestra-WebIntel/2.1",
            "--resolve",
            &resolve_arg,
            "--",
            url,
        ])
        .output()
        .map_err(|e| format!("live https curl exec failed: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "live https fetch failed (exit {:?}): {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    if out.stdout.len() > MAX_RESEARCH_BODY_BYTES {
        return Err("Response exceeded safe extraction ceiling".into());
    }
    let body = String::from_utf8_lossy(&out.stdout);
    Ok((host, extract_clean_text(&body)))
}

/// Fail-closed SSRF and privacy validator for research URLs.
pub fn validate_research_url(url: &str, mode: ExecutionMode) -> Result<String, String> {
    if !mode.allows_network() {
        return Err(format!("Web retrieval blocked by {:?} privacy mode", mode));
    }
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err("Only https:// URLs are permitted for web intelligence".into());
    }
    let without_scheme = &trimmed["https://".len()..];
    let host_port = without_scheme
        .split('/')
        .next()
        .unwrap_or("")
        .split('?')
        .next()
        .unwrap_or("");
    if host_port.is_empty() || host_port.contains('@') {
        return Err("Invalid or credential-bearing URL host rejected".into());
    }
    let host = if host_port.starts_with('[') {
        host_port
            .trim_start_matches('[')
            .split(']')
            .next()
            .unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    }
    .to_ascii_lowercase();

    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err(format!("SSRF blocked: private/local host '{}'", host));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err(format!("SSRF blocked: non-public IP '{}'", ip));
        }
    }
    Ok(host)
}

/// Strips `<script>`, `<style>`, and HTML tags to extract bounded plain text.
pub fn extract_clean_text(html: &str) -> String {
    let capped = if html.len() > MAX_RESEARCH_BODY_BYTES {
        &html[..MAX_RESEARCH_BODY_BYTES]
    } else {
        html
    };
    let mut out = String::with_capacity(capped.len().min(8192));
    let mut in_tag = false;
    let mut skip_block: Option<&str> = None;
    let bytes = capped.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if let Some(end_tag) = skip_block {
            if capped[i..].to_ascii_lowercase().starts_with(end_tag) {
                i += end_tag.len();
                skip_block = None;
            } else {
                i += 1;
            }
            continue;
        }
        let ch = capped[i..].chars().next().unwrap_or(' ');
        if ch == '<' {
            let rem_low = capped[i..].to_ascii_lowercase();
            if rem_low.starts_with("<script") {
                skip_block = Some("</script>");
            } else if rem_low.starts_with("<style") {
                skip_block = Some("</style>");
            } else {
                in_tag = true;
            }
            i += 1;
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                out.push(' ');
            }
            i += ch.len_utf8();
            continue;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn sha256_hex(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Persistent SQLite + FTS5 Evidence & Knowledge Graph store.
pub struct EvidenceStore {
    conn: Connection,
}

impl EvidenceStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("open evidence db: {}", e))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS research_sources (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                canonical_domain TEXT NOT NULL,
                retrieved_at_ms INTEGER NOT NULL,
                content_sha256 TEXT NOT NULL,
                extracted_text TEXT NOT NULL,
                trust_tier TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS knowledge_edges (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                subject TEXT NOT NULL,
                predicate TEXT NOT NULL,
                object TEXT NOT NULL,
                source_url TEXT NOT NULL,
                retrieved_at_ms INTEGER NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS research_fts USING fts5(
                url, canonical_domain, extracted_text
            );",
        )
        .map_err(|e| format!("init evidence schema: {}", e))?;
        Ok(Self { conn })
    }

    pub fn record_source(
        &self,
        url: &str,
        canonical_domain: &str,
        retrieved_at_ms: u64,
        raw_html: &str,
    ) -> Result<ResearchSourceRecord, String> {
        let clean = extract_clean_text(raw_html);
        let hash = sha256_hex(&clean);
        let trust = "untrusted_external_evidence".to_string();
        self.conn
            .execute(
                "INSERT INTO research_sources (url, canonical_domain, retrieved_at_ms, content_sha256, extracted_text, trust_tier)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![url, canonical_domain, retrieved_at_ms as i64, hash, clean, trust],
            )
            .map_err(|e| format!("insert source: {}", e))?;
        self.conn
            .execute(
                "INSERT INTO research_fts (url, canonical_domain, extracted_text) VALUES (?1, ?2, ?3)",
                params![url, canonical_domain, clean],
            )
            .map_err(|e| format!("insert fts: {}", e))?;
        Ok(ResearchSourceRecord {
            url: url.to_string(),
            canonical_domain: canonical_domain.to_string(),
            retrieved_at_ms,
            content_sha256: hash,
            extracted_text: clean,
            trust_tier: trust,
        })
    }

    pub fn add_graph_edge(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        source_url: &str,
        retrieved_at_ms: u64,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO knowledge_edges (subject, predicate, object, source_url, retrieved_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![subject, predicate, object, source_url, retrieved_at_ms as i64],
            )
            .map_err(|e| format!("insert edge: {}", e))?;
        Ok(())
    }

    pub fn search_evidence(&self, query: &str, limit: usize) -> Result<Vec<(String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT url, extracted_text FROM research_fts WHERE research_fts MATCH ?1 LIMIT ?2")
            .map_err(|e| format!("prepare fts search: {}", e))?;
        let rows = stmt
            .query_map(params![query, limit.clamp(1, 32) as i64], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| format!("query fts: {}", e))?;
        let mut out = Vec::new();
        for r in rows.flatten() {
            out.push(r);
        }
        Ok(out)
    }
}

/// Evaluates claims with strict source-independence & syndication deduplication.
pub fn verify_claims(topic: &str, claims: &[ExtractedClaim]) -> VerificationSynthesis {
    let mut seen_hashes: HashSet<&str> = HashSet::new();
    let mut support_domains: HashSet<&str> = HashSet::new();
    let mut refute_domains: HashSet<&str> = HashSet::new();
    let mut citations = Vec::new();
    let mut syndicated_ignored = 0usize;

    for c in claims {
        if !seen_hashes.insert(c.content_sha256.as_str()) {
            syndicated_ignored += 1;
            continue;
        }
        citations.push(c.source_url.clone());
        match c.stance.as_str() {
            "supports" => {
                support_domains.insert(c.canonical_domain.as_str());
            }
            "refutes" => {
                refute_domains.insert(c.canonical_domain.as_str());
            }
            _ => {}
        }
    }

    let classification = if !support_domains.is_empty() && !refute_domains.is_empty() {
        ClaimClassification::UnresolvedContradiction
    } else if support_domains.len() >= 2 {
        ClaimClassification::VerifiedFact
    } else if support_domains.len() == 1 || refute_domains.len() == 1 {
        ClaimClassification::ReportedClaim
    } else {
        ClaimClassification::Unknown
    };

    VerificationSynthesis {
        topic: topic.to_string(),
        classification,
        independent_supporting_domains: support_domains.len(),
        independent_refuting_domains: refute_domains.len(),
        syndicated_duplicates_ignored: syndicated_ignored,
        citations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_guard_blocks_private_loopback_metadata_and_offline_mode() {
        assert!(validate_research_url("https://docs.rs/iroh", ExecutionMode::StrictOffline).is_err());
        assert!(validate_research_url("http://docs.rs/iroh", ExecutionMode::Hybrid).is_err());
        assert!(validate_research_url("https://127.0.0.1/admin", ExecutionMode::Hybrid).is_err());
        assert!(validate_research_url("https://169.254.169.254/latest/meta-data", ExecutionMode::Hybrid).is_err());
        assert!(validate_research_url("https://10.0.0.1/internal", ExecutionMode::Hybrid).is_err());
        assert!(validate_research_url("https://[::ffff:127.0.0.1]/admin", ExecutionMode::Hybrid).is_err());
        assert_eq!(
            validate_research_url("https://docs.rs/iroh/0.98.2", ExecutionMode::Hybrid).unwrap(),
            "docs.rs"
        );
    }

    #[test]
    fn evidence_store_extracts_html_deduplicates_syndication_and_detects_contradictions() {
        let tmp = std::env::temp_dir().join(format!("orch-web-intel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let store = EvidenceStore::open(&tmp.join("evidence.sqlite")).unwrap();

        let rec1 = store
            .record_source(
                "https://docs.rs/iroh",
                "docs.rs",
                1_700_000_001,
                "<html><head><script>alert(1)</script></head><body><h1>iroh 0.98.2</h1><p>QUIC P2P with MSRV 1.89.</p></body></html>",
            )
            .unwrap();
        assert!(!rec1.extracted_text.contains("alert(1)"));
        assert!(rec1.extracted_text.contains("iroh 0.98.2"));
        assert_eq!(rec1.trust_tier, "untrusted_external_evidence");

        store
            .add_graph_edge("iroh", "requires_msrv", "1.89", &rec1.url, 1_700_000_001)
            .unwrap();
        let hits = store.search_evidence("QUIC", 5).unwrap();
        assert_eq!(hits.len(), 1);

        // Syndicated duplicate (same content hash) must NOT inflate independent count
        let syn = verify_claims(
            "iroh-msrv",
            &[
                ExtractedClaim {
                    topic: "iroh-msrv".into(),
                    statement: "iroh 0.98.2 requires Rust 1.89".into(),
                    stance: "supports".into(),
                    source_url: "https://docs.rs/iroh".into(),
                    canonical_domain: "docs.rs".into(),
                    content_sha256: rec1.content_sha256.clone(),
                },
                ExtractedClaim {
                    topic: "iroh-msrv".into(),
                    statement: "iroh 0.98.2 requires Rust 1.89".into(),
                    stance: "supports".into(),
                    source_url: "https://mirror.example.org/iroh".into(),
                    canonical_domain: "mirror.example.org".into(),
                    content_sha256: rec1.content_sha256.clone(),
                },
            ],
        );
        assert_eq!(syn.classification, ClaimClassification::ReportedClaim);
        assert_eq!(syn.independent_supporting_domains, 1);
        assert_eq!(syn.syndicated_duplicates_ignored, 1);

        // Conflicting independent source yields UnresolvedContradiction
        let conflict = verify_claims(
            "iroh-msrv",
            &[
                ExtractedClaim {
                    topic: "iroh-msrv".into(),
                    statement: "MSRV 1.89".into(),
                    stance: "supports".into(),
                    source_url: "https://docs.rs/iroh".into(),
                    canonical_domain: "docs.rs".into(),
                    content_sha256: "hash_a".into(),
                },
                ExtractedClaim {
                    topic: "iroh-msrv".into(),
                    statement: "MSRV 1.91".into(),
                    stance: "refutes".into(),
                    source_url: "https://github.com/n0-computer/iroh".into(),
                    canonical_domain: "github.com".into(),
                    content_sha256: "hash_b".into(),
                },
            ],
        );
        assert_eq!(conflict.classification, ClaimClassification::UnresolvedContradiction);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    #[ignore = "Live HTTPS web intelligence verification against two independent primary sources"]
    fn live_https_web_intel_two_independent_sources() {
        let tmp = std::env::temp_dir().join(format!("orch-web-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let store = EvidenceStore::open(&tmp.join("live_evidence.sqlite")).unwrap();

        let (dom1, txt1) = fetch_and_extract_live_https("https://www.rust-lang.org/", ExecutionMode::Hybrid)
            .expect("live fetch rust-lang.org");
        assert!(!txt1.is_empty());
        let r1 = store.record_source("https://www.rust-lang.org/", &dom1, 1_700_000_100, &txt1).unwrap();

        let (dom2, txt2) = fetch_and_extract_live_https("https://docs.rs/", ExecutionMode::Hybrid)
            .expect("live fetch docs.rs");
        assert!(!txt2.is_empty());
        let r2 = store.record_source("https://docs.rs/", &dom2, 1_700_000_101, &txt2).unwrap();

        assert_ne!(r1.canonical_domain, r2.canonical_domain);
        assert_ne!(r1.content_sha256, r2.content_sha256);

        let syn = verify_claims(
            "rust-ecosystem-online",
            &[
                ExtractedClaim {
                    topic: "rust-ecosystem-online".into(),
                    statement: "Rust primary documentation and crate registry reachable over HTTPS".into(),
                    stance: "supports".into(),
                    source_url: r1.url.clone(),
                    canonical_domain: r1.canonical_domain.clone(),
                    content_sha256: r1.content_sha256.clone(),
                },
                ExtractedClaim {
                    topic: "rust-ecosystem-online".into(),
                    statement: "Rust primary documentation and crate registry reachable over HTTPS".into(),
                    stance: "supports".into(),
                    source_url: r2.url.clone(),
                    canonical_domain: r2.canonical_domain.clone(),
                    content_sha256: r2.content_sha256.clone(),
                },
            ],
        );
        println!(
            "LIVE_WEB_INTEL: dom1={} ({} chars), dom2={} ({} chars), classification={:?}, independent_domains={}",
            r1.canonical_domain,
            r1.extracted_text.len(),
            r2.canonical_domain,
            r2.extracted_text.len(),
            syn.classification,
            syn.independent_supporting_domains
        );
        assert_eq!(syn.classification, ClaimClassification::VerifiedFact);
        assert_eq!(syn.independent_supporting_domains, 2);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
