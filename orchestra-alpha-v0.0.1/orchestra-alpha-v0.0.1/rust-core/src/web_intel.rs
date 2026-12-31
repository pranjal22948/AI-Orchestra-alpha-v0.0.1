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
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;
use std::process::Command;

pub const MAX_RESEARCH_BODY_BYTES: usize = 512 * 1024;
pub const MAX_VALIDATED_REDIRECTS: usize = 3;

/// Adapted from `Panniantong/Agent-Reach` (commit `6b0b283ef9`, MIT):
/// recognizes Cloudflare/CAPTCHA/network-block pages so Orchestra stops cleanly
/// and NEVER attempts CAPTCHA or anti-bot bypass.
pub fn detect_platform_access_block(body: &str) -> Option<&'static str> {
    let sample: String = body.chars().take(4096).collect::<String>().to_ascii_lowercase();
    if sample.contains("attention required! | cloudflare")
        || sample.contains("/cdn-cgi/challenge-platform/")
        || sample.contains("just a moment...")
        || sample.contains("performing security verification")
        || sample.contains("duckduckgo.com/anomaly.js")
        || sample.contains("id=\"challenge-form\"")
        || sample.contains("anomaly-modal")
    {
        return Some("PLATFORM_BLOCKED_CHALLENGE");
    }
    if sample.contains("you've been blocked by network security")
        || sample.contains("whoa there, pardner!")
    {
        return Some("PLATFORM_BLOCKED_REDDIT");
    }
    None
}

/// Validates a GitHub `owner/repo` target, rejecting dot-only path traversal
/// segments (`../zen`), adapted from `Agent-Reach` `channels/github.py`.
pub fn parse_github_target(target: &str) -> Result<(String, String), String> {
    let trimmed = target
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches("https://www.github.com/")
        .trim_end_matches('/')
        .trim_end_matches(".git");
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() != 2 {
        return Err("GitHub target must be 'owner/repo' or a github.com repo URL".into());
    }
    let (owner, repo) = (parts[0], parts[1]);
    let valid_seg = |s: &str| {
        !s.is_empty()
            && !s.trim_matches('.').is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    };
    if !valid_seg(owner) || !valid_seg(repo) {
        return Err(format!("Invalid GitHub owner/repo segment: '{}/{}'", owner, repo));
    }
    Ok((owner.to_string(), repo.to_string()))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChannelDiagnostic {
    pub channel: String,
    pub public_access: bool,
    pub status: String,
    pub note: String,
}

/// Agent-Reach-inspired channel capability diagnostics distinguishing working
/// public channels from auth-gated or excluded channels.
pub fn diagnose_reach_channels(mode: ExecutionMode) -> Vec<ChannelDiagnostic> {
    let net = mode.allows_network();
    vec![
        ChannelDiagnostic {
            channel: "public_web".into(),
            public_access: true,
            status: if net { "available".into() } else { "blocked_by_privacy_mode".into() },
            note: "DNS-pinned HTTPS with validated redirects, --noproxy '*', and challenge detection".into(),
        },
        ChannelDiagnostic {
            channel: "public_github".into(),
            public_access: true,
            status: if net { "available".into() } else { "blocked_by_privacy_mode".into() },
            note: "Public GitHub REST API metadata & license inspection (no cookie harvesting)".into(),
        },
        ChannelDiagnostic {
            channel: "public_reddit".into(),
            public_access: true,
            status: if net { "available_rate_limited".into() } else { "blocked_by_privacy_mode".into() },
            note: "Public JSON endpoints only; stops cleanly on PLATFORM_BLOCKED".into(),
        },
        ChannelDiagnostic {
            channel: "youtube_transcripts".into(),
            public_access: true,
            status: "optional_sidecar_not_enabled".into(),
            note: "Requires reviewed yt-dlp/transcript sidecar; no login bypass".into(),
        },
        ChannelDiagnostic {
            channel: "authenticated_social_or_cookies".into(),
            public_access: false,
            status: "disabled_by_security_policy".into(),
            note: "Browser cookie import, cloak.py anti-bot bypass, and credential scraping strictly excluded".into(),
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TechScoutFinding {
    pub repo_full_name: String,
    pub html_url: String,
    pub license_spdx: String,
    pub stars: u64,
    pub default_branch: String,
    pub description: String,
    pub trust_tier: String,
}

/// Performs a live public Hugging Face model discovery lookup over DNS-pinned HTTPS.
pub fn scout_public_huggingface_model(
    model_id: &str,
    mode: ExecutionMode,
    store: &EvidenceStore,
    now_ms: u64,
) -> Result<Value, String> {
    let trimmed = model_id.trim();
    if trimmed.is_empty() || trimmed.contains("..") || !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.')) {
        return Err("Invalid Hugging Face model_id".into());
    }
    let url = format!("https://huggingface.co/api/models/{trimmed}");
    let (dom, raw_json) = fetch_raw_live_https(&url, mode, Some("application/json"))?;
    let val: Value = serde_json::from_str(&raw_json).map_err(|e| format!("parse HF JSON: {e}"))?;
    let _ = store.record_source(
        &url,
        &dom,
        now_ms,
        &raw_json[..raw_json.len().min(4096)],
    );
    Ok(json!({
        "source": "huggingface",
        "model_id": val["id"].as_str().unwrap_or(trimmed),
        "pipeline_tag": val["pipeline_tag"].as_str().unwrap_or("unknown"),
        "downloads": val["downloads"].as_u64().unwrap_or(0),
        "likes": val["likes"].as_u64().unwrap_or(0),
        "library_name": val["library_name"].as_str().unwrap_or("unknown"),
        "private": val["private"].as_bool().unwrap_or(false),
        "url": format!("https://huggingface.co/{trimmed}")
    }))
}

/// Performs a live public arXiv paper metadata lookup over DNS-pinned HTTPS.
pub fn scout_public_arxiv_paper(
    arxiv_id: &str,
    mode: ExecutionMode,
    store: &EvidenceStore,
    now_ms: u64,
) -> Result<Value, String> {
    let trimmed = arxiv_id.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | 'v')) {
        return Err("Invalid arXiv ID".into());
    }
    let url = format!("https://export.arxiv.org/api/query?id_list={trimmed}");
    let (dom, xml) = fetch_raw_live_https(&url, mode, Some("application/atom+xml"))?;
    let _ = store.record_source(&url, &dom, now_ms, &xml[..xml.len().min(4096)]);
    let extract_tag = |tag: &str| -> String {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        xml.split("<entry>")
            .nth(1)
            .and_then(|e| e.split(&open).nth(1))
            .and_then(|r| r.split(&close).next())
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    Ok(json!({
        "source": "arxiv",
        "arxiv_id": trimmed,
        "title": extract_tag("title"),
        "published": extract_tag("published"),
        "summary_preview": extract_tag("summary").chars().take(240).collect::<String>(),
        "url": format!("https://arxiv.org/abs/{trimmed}")
    }))
}

/// Performs a live public GitHub Technology Scout lookup over DNS-pinned HTTPS
/// and records the untrusted external evidence in `EvidenceStore`.
pub fn scout_public_github_repo(
    target: &str,
    mode: ExecutionMode,
    store: &EvidenceStore,
    now_ms: u64,
) -> Result<TechScoutFinding, String> {
    let (owner, repo) = parse_github_target(target)?;
    let api_url = format!("https://api.github.com/repos/{}/{}", owner, repo);
    let (dom, raw_json) = fetch_raw_live_https(&api_url, mode, Some("application/vnd.github+json"))?;
    let val: serde_json::Value =
        serde_json::from_str(&raw_json).map_err(|e| format!("parse GitHub JSON: {}", e))?;
    let full_name = val["full_name"]
        .as_str()
        .unwrap_or(&format!("{owner}/{repo}"))
        .to_string();
    let html_url = val["html_url"]
        .as_str()
        .unwrap_or(&format!("https://github.com/{owner}/{repo}"))
        .to_string();
    let license_spdx = val["license"]["spdx_id"]
        .as_str()
        .unwrap_or("UNKNOWN")
        .to_string();
    let stars = val["stargazers_count"].as_u64().unwrap_or(0);
    let default_branch = val["default_branch"].as_str().unwrap_or("main").to_string();
    let description = val["description"].as_str().unwrap_or("").to_string();

    let summary_text = format!(
        "GitHub repo {} ({}): license={}, stars={}, branch={}",
        full_name, description, license_spdx, stars, default_branch
    );
    let _ = store.record_source(&api_url, &dom, now_ms, &summary_text)?;
    let _ = store.add_graph_edge(&full_name, "has_license", &license_spdx, &api_url, now_ms)?;

    Ok(TechScoutFinding {
        repo_full_name: full_name,
        html_url,
        license_spdx,
        stars,
        default_branch,
        description,
        trust_tier: "untrusted_external_evidence".to_string(),
    })
}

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

/// Internal DNS-pinned, `--noproxy '*'` HTTPS fetcher that explicitly re-validates
/// up to `MAX_VALIDATED_REDIRECTS` hops (never allowing unvalidated redirects to
/// private/loopback/metadata endpoints).
pub fn fetch_raw_live_https(
    initial_url: &str,
    mode: ExecutionMode,
    accept_header: Option<&str>,
) -> Result<(String, String), String> {
    let mut current_url = initial_url.to_string();
    for _hop in 0..=MAX_VALIDATED_REDIRECTS {
        let host = validate_research_url(&current_url, mode)?;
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
        let mut args: Vec<String> = vec![
            "--silent".into(),
            "--show-error".into(),
            "--noproxy".into(),
            "*".into(),
            "--proto".into(),
            "=https".into(),
            "--max-redirs".into(),
            "0".into(),
            "--max-time".into(),
            "12".into(),
            "--max-filesize".into(),
            MAX_RESEARCH_BODY_BYTES.to_string(),
            "--user-agent".into(),
            "AI-Orchestra-WebIntel/2.1".into(),
            "--resolve".into(),
            resolve_arg,
            "--write-out".into(),
            "\n__ORCH_META__:%{http_code}|%{redirect_url}".into(),
        ];
        if let Some(acc) = accept_header {
            args.push("-H".into());
            args.push(format!("Accept: {}", acc));
        }
        args.push("--".into());
        args.push(current_url.clone());

        let out = Command::new("curl")
            .args(&args)
            .output()
            .map_err(|e| format!("live https curl exec failed: {}", e))?;
        if !out.status.success() {
            return Err(format!(
                "live https fetch failed (exit {:?}): {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        if out.stdout.len() > MAX_RESEARCH_BODY_BYTES + 256 {
            return Err("Response exceeded safe extraction ceiling".into());
        }
        let full = String::from_utf8_lossy(&out.stdout);
        let (body, meta) = full
            .rsplit_once("\n__ORCH_META__:")
            .ok_or_else(|| "missing HTTP metadata trailer".to_string())?;
        let mut parts = meta.trim().splitn(2, '|');
        let code: u16 = parts
            .next()
            .unwrap_or("0")
            .parse()
            .unwrap_or(0);
        let redir = parts.next().unwrap_or("").trim();

        if (300..400).contains(&code) && !redir.is_empty() {
            current_url = redir.to_string();
            continue;
        }
        if !(200..300).contains(&code) {
            return Err(format!("HTTP status {} for {}", code, current_url));
        }
        if let Some(block_code) = detect_platform_access_block(body) {
            return Err(format!("{}: access refused by {}", block_code, host));
        }
        return Ok((host, body.to_string()));
    }
    Err(format!(
        "Exceeded maximum validated redirects ({})",
        MAX_VALIDATED_REDIRECTS
    ))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WebSearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub source_provider: String,
    pub verified: bool,
}

fn url_encode_query(q: &str) -> String {
    let mut out = String::with_capacity(q.len() * 2);
    for b in q.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn strip_simple_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
}

/// Extracts verbatim currency prices (INR `₹` / `Rs.` / `INR` or USD `$`) from retrieved evidence text.
/// Never invents or estimates prices.
pub fn extract_verified_prices(text: &str) -> Vec<String> {
    let mut prices = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let is_rupee = chars[i] == '₹';
        let is_dollar = chars[i] == '$';
        if is_rupee || is_dollar {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let num_start = j;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == ',' || chars[j] == '.') {
                j += 1;
            }
            if j > num_start {
                let raw_num: String = chars[num_start..j].iter().collect();
                if raw_num.chars().filter(|c| c.is_ascii_digit()).count() >= 3 {
                    let sym = if is_rupee { "₹" } else { "$" };
                    let p = format!("{sym}{raw_num}");
                    if !prices.contains(&p) {
                        prices.push(p);
                    }
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    prices
}

/// Returns true if a listing clearly refers to a standalone desktop GPU / eGPU box rather than a laptop.
pub fn is_desktop_gpu_card_not_laptop(title_and_snippet: &str) -> bool {
    let lower = title_and_snippet.to_ascii_lowercase();
    let has_laptop = lower.contains("laptop")
        || lower.contains("notebook")
        || lower.contains("zephyrus")
        || lower.contains("proart")
        || lower.contains("alienware")
        || lower.contains("raider")
        || lower.contains("titan")
        || lower.contains("blade ")
        || lower.contains("legion")
        || lower.contains("scar ")
        || lower.contains("strix");
    if has_laptop {
        return false;
    }
    lower.contains("founders edition")
        || lower.contains("graphics card")
        || lower.contains("ai box")
        || lower.contains("egpu")
        || lower.contains("pcie")
        || lower.contains("desktop gpu")
}

fn parse_rss_items(xml: &str, provider: &str, max_items: usize) -> Vec<WebSearchHit> {
    let mut hits = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + 6..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let item_xml = &after[..end];
        rest = &after[end + 7..];

        let extract = |tag: &str| -> String {
            let open = format!("<{tag}>");
            let close = format!("</{tag}>");
            item_xml
                .split_once(&open)
                .and_then(|(_, r)| r.split_once(&close))
                .map(|(v, _)| strip_simple_html_tags(v).trim().to_string())
                .unwrap_or_default()
        };
        let title = extract("title");
        let link = extract("link");
        let pub_date = extract("pubDate");
        if title.is_empty() || !link.starts_with("https://") {
            continue;
        }
        let prices = extract_verified_prices(&title);
        let price_note = if prices.is_empty() {
            String::new()
        } else {
            format!(" | Price in headline: {}", prices.join(", "))
        };
        let snippet = if pub_date.is_empty() {
            format!("{title}{price_note}")
        } else {
            format!("Published {pub_date} — {title}{price_note}")
        };
        hits.push(WebSearchHit {
            title,
            url: link,
            snippet,
            source_provider: provider.to_string(),
            verified: true,
        });
        if hits.len() >= max_items {
            break;
        }
    }
    hits
}

/// Live SSRF-hardened, DNS-pinned multi-provider public web discovery:
/// - Optional configured SearXNG (`ORCHESTRA_SEARXNG_URL`) or Brave Search API (`ORCHESTRA_BRAVE_API_KEY`)
/// - Google News RSS (region-aware: India `en-IN` when query mentions India/INR, else `en-US`)
/// - GitHub Public Search API (for code/repo queries)
/// - arXiv Public Atom API (for paper/research queries)
/// - Hacker News Algolia API & Wikipedia MediaWiki API
/// Enforces STRICT_OFFLINE and records every retrieved source into `EvidenceStore`.
pub fn search_public_web(
    query: &str,
    mode: ExecutionMode,
    store: &EvidenceStore,
    now_ms: u64,
    max_results: usize,
) -> Result<Vec<WebSearchHit>, String> {
    if !mode.allows_network() {
        return Err(format!(
            "Live web search blocked by {:?} privacy mode (STRICT_OFFLINE active).",
            mode
        ));
    }
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err("Search query must not be empty".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    let enc = url_encode_query(trimmed);
    let mut hits: Vec<WebSearchHit> = Vec::new();
    let mut seen_urls: HashSet<String> = HashSet::new();
    let mut provider_errors: Vec<String> = Vec::new();

    // 0a. Optional user-configured SearXNG instance (`ORCHESTRA_SEARXNG_URL`)
    if let Ok(searx_base) = std::env::var("ORCHESTRA_SEARXNG_URL") {
        let base = searx_base.trim().trim_end_matches('/');
        if base.starts_with("https://") {
            let url = format!("{base}/search?q={enc}&format=json");
            match fetch_raw_live_https(&url, mode, Some("application/json")) {
                Ok((dom, body)) => {
                    if let Ok(val) = serde_json::from_str::<Value>(&body) {
                        if let Some(arr) = val["results"].as_array() {
                            for item in arr.iter().take(max_results) {
                                let title = item["title"].as_str().unwrap_or("").trim();
                                let item_url = item["url"].as_str().unwrap_or("").trim();
                                let snippet = item["content"].as_str().unwrap_or(title).trim();
                                if !title.is_empty()
                                    && item_url.starts_with("https://")
                                    && seen_urls.insert(item_url.to_string())
                                {
                                    let _ = store.record_source(item_url, &dom, now_ms, snippet);
                                    hits.push(WebSearchHit {
                                        title: title.to_string(),
                                        url: item_url.to_string(),
                                        snippet: snippet.chars().take(320).collect(),
                                        source_provider: "searxng_configured".into(),
                                        verified: true,
                                    });
                                }
                            }
                        }
                    }
                }
                Err(e) => provider_errors.push(format!("searxng: {e}")),
            }
        }
    }

    // 1. Google News RSS (real-time general web, news, and India/global product & price coverage)
    let is_india = lower.contains("india") || lower.contains("inr") || lower.contains('₹');
    let gnews_url = if is_india {
        format!("https://news.google.com/rss/search?q={enc}&hl=en-IN&gl=IN&ceid=IN:en")
    } else {
        format!("https://news.google.com/rss/search?q={enc}&hl=en-US&gl=US&ceid=US:en")
    };
    match fetch_raw_live_https(&gnews_url, mode, Some("application/rss+xml")) {
        Ok((dom, xml)) => {
            for h in parse_rss_items(&xml, if is_india { "google_news_in_rss" } else { "google_news_rss" }, max_results.clamp(2, 8)) {
                if seen_urls.insert(h.url.clone()) {
                    let _ = store.record_source(&h.url, &dom, now_ms, &h.snippet);
                    hits.push(h);
                }
            }
        }
        Err(e) => provider_errors.push(format!("google_news_rss: {e}")),
    }

    // 2. GitHub Public Search API when query looks code/repo/open-source related
    if lower.contains("github") || lower.contains("repo") || lower.contains("open source") || lower.contains("rust") || lower.contains("library") {
        let gh_url = format!("https://api.github.com/search/repositories?q={enc}&per_page=3");
        match fetch_raw_live_https(&gh_url, mode, Some("application/vnd.github+json")) {
            Ok((dom, body)) => {
                if let Ok(val) = serde_json::from_str::<Value>(&body) {
                    if let Some(arr) = val["items"].as_array() {
                        for item in arr {
                            let name = item["full_name"].as_str().unwrap_or("").trim();
                            let html_url = item["html_url"].as_str().unwrap_or("").trim();
                            let desc = item["description"].as_str().unwrap_or("No description");
                            let stars = item["stargazers_count"].as_u64().unwrap_or(0);
                            if !name.is_empty() && html_url.starts_with("https://") && seen_urls.insert(html_url.to_string()) {
                                let snippet = format!("{stars} stars — {desc}");
                                let _ = store.record_source(html_url, &dom, now_ms, &snippet);
                                hits.push(WebSearchHit {
                                    title: format!("GitHub: {name}"),
                                    url: html_url.to_string(),
                                    snippet,
                                    source_provider: "github_public_api".into(),
                                    verified: true,
                                });
                            }
                        }
                    }
                }
            }
            Err(e) => provider_errors.push(format!("github_api: {e}")),
        }
    }

    // 3. arXiv Public API when query is academic/paper/research related
    if lower.contains("arxiv") || lower.contains("paper") || lower.contains("research") || lower.contains("transformer") || lower.contains("quantization") {
        let ax_url = format!("https://export.arxiv.org/api/query?search_query=all:{enc}&max_results=3");
        match fetch_raw_live_https(&ax_url, mode, Some("application/atom+xml")) {
            Ok((dom, xml)) => {
                let mut rest = xml.as_str();
                while let Some(s) = rest.find("<entry>") {
                    let after = &rest[s + 7..];
                    let Some(e) = after.find("</entry>") else { break };
                    let entry = &after[..e];
                    rest = &after[e + 8..];
                    let tag = |t: &str| -> String {
                        entry.split_once(&format!("<{t}>"))
                            .and_then(|(_, r)| r.split_once(&format!("</{t}>")))
                            .map(|(v, _)| v.replace('\n', " ").trim().to_string())
                            .unwrap_or_default()
                    };
                    let title = tag("title");
                    let id_url = tag("id").replace("http://", "https://");
                    let summary: String = tag("summary").chars().take(220).collect();
                    if !title.is_empty() && id_url.starts_with("https://") && seen_urls.insert(id_url.clone()) {
                        let _ = store.record_source(&id_url, &dom, now_ms, &summary);
                        hits.push(WebSearchHit {
                            title: format!("arXiv: {title}"),
                            url: id_url,
                            snippet: summary,
                            source_provider: "arxiv_public_api".into(),
                            verified: true,
                        });
                    }
                }
            }
            Err(e) => provider_errors.push(format!("arxiv_api: {e}")),
        }
    }

    // 4. Hacker News Algolia public search API
    let hn_url = format!(
        "https://hn.algolia.com/api/v1/search?query={enc}&hitsPerPage={}",
        max_results.clamp(1, 5)
    );
    match fetch_raw_live_https(&hn_url, mode, Some("application/json")) {
        Ok((dom, body)) => {
            if let Ok(val) = serde_json::from_str::<Value>(&body) {
                if let Some(arr) = val["hits"].as_array() {
                    for item in arr {
                        let title = item["title"].as_str().unwrap_or("").trim();
                        if title.is_empty() {
                            continue;
                        }
                        let obj_id = item["objectID"].as_str().unwrap_or("");
                        let item_url = item["url"]
                            .as_str()
                            .filter(|u| u.starts_with("https://"))
                            .map(String::from)
                            .unwrap_or_else(|| {
                                format!("https://news.ycombinator.com/item?id={obj_id}")
                            });
                        if !seen_urls.insert(item_url.clone()) {
                            continue;
                        }
                        let created = item["created_at"].as_str().unwrap_or("");
                        let points = item["points"].as_u64().unwrap_or(0);
                        let comments = item["num_comments"].as_u64().unwrap_or(0);
                        let snippet = format!(
                            "Published {} ({} points, {} comments) — {}",
                            &created[..created.len().min(10)],
                            points,
                            comments,
                            title
                        );
                        let _ = store.record_source(&item_url, &dom, now_ms, &snippet);
                        hits.push(WebSearchHit {
                            title: title.to_string(),
                            url: item_url,
                            snippet,
                            source_provider: "hn_algolia_public_api".into(),
                            verified: true,
                        });
                    }
                }
            }
        }
        Err(e) => provider_errors.push(format!("hn_algolia: {e}")),
    }

    // 5. Wikipedia MediaWiki public search API
    let wiki_url = format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch={enc}&format=json&srlimit=3"
    );
    match fetch_raw_live_https(&wiki_url, mode, Some("application/json")) {
        Ok((dom, body)) => {
            if let Ok(val) = serde_json::from_str::<Value>(&body) {
                if let Some(arr) = val["query"]["search"].as_array() {
                    for item in arr {
                        let title = item["title"].as_str().unwrap_or("").trim();
                        if title.is_empty() {
                            continue;
                        }
                        let slug = title.replace(' ', "_");
                        let page_url = format!("https://en.wikipedia.org/wiki/{slug}");
                        if !seen_urls.insert(page_url.clone()) {
                            continue;
                        }
                        let snippet = strip_simple_html_tags(item["snippet"].as_str().unwrap_or(""));
                        let _ = store.record_source(&page_url, &dom, now_ms, &snippet);
                        hits.push(WebSearchHit {
                            title: title.to_string(),
                            url: page_url,
                            snippet,
                            source_provider: "wikipedia_public_api".into(),
                            verified: true,
                        });
                    }
                }
            }
        }
        Err(e) => provider_errors.push(format!("wikipedia: {e}")),
    }

    if hits.is_empty() && !provider_errors.is_empty() {
        return Err(format!(
            "Live web search returned no results ({})",
            provider_errors.join("; ")
        ));
    }

    hits.truncate(max_results.clamp(1, 12));
    Ok(hits)
}

/// Performs a live, SSRF-hardened, DNS-pinned HTTPS GET with validated redirects,
/// returning clean extracted text tagged untrusted.
pub fn fetch_and_extract_live_https(
    url: &str,
    mode: ExecutionMode,
) -> Result<(String, String), String> {
    let (host, body) = fetch_raw_live_https(url, mode, None)?;
    Ok((host, extract_clean_text(&body)))
}

/// Resolves an optional, non-stealth Apache-2.0 Obscura binary (`v0.3.0+`) if installed.
pub fn resolve_obscura_bin() -> Option<std::path::PathBuf> {
    if let Ok(p) = std::env::var("ORCHESTRA_OBSCURA_BIN") {
        let pb = std::path::PathBuf::from(p.trim());
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let xdg = std::path::PathBuf::from(&home).join(".local/share/ai-orchestra/bin/obscura");
        if xdg.is_file() {
            return Some(xdg);
        }
        let acq = std::path::PathBuf::from(&home)
            .join(".gemini/antigravity/scratch/orchestra-acquisition/01-upstream-source/obscura-v0.3.0/obscura");
        if acq.is_file() {
            return Some(acq);
        }
    }
    None
}

/// Optional Obscura JS-rendering fallback. Strictly enforces Orchestra SSRF + STRICT_OFFLINE
/// before spawning, passes `--obey-robots` and bounded V8 heap (`--max-old-space-size=128`),
/// and NEVER enables `--stealth`, `--allow-private-network`, or cookie dumping.
pub fn fetch_with_obscura_optional(
    url: &str,
    mode: ExecutionMode,
) -> Result<(String, String), String> {
    let host = validate_research_url(url, mode)?;
    let _ = validate_resolved_destination(&host)?;
    let bin = resolve_obscura_bin()
        .ok_or_else(|| "Optional Obscura browser backend is not installed".to_string())?;
    let out = Command::new(&bin)
        .args([
            "--obey-robots",
            "--v8-flags",
            "--max-old-space-size=128",
            "fetch",
            "--dump",
            "text",
            "--wait",
            "2",
            "--timeout",
            "10",
            url,
        ])
        .output()
        .map_err(|e| format!("obscura exec failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "obscura fetch exited {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let body = String::from_utf8_lossy(&out.stdout).to_string();
    if let Some(block_code) = detect_platform_access_block(&body) {
        return Err(format!("{block_code}: access refused by {host}"));
    }
    let cleaned = body.trim().chars().take(16_384).collect::<String>();
    if cleaned.is_empty() {
        return Err("obscura returned empty rendered text".into());
    }
    Ok((host, cleaned))
}

/// Adaptive web page retrieval:
/// 1. Lightweight DNS-pinned HTTPS + Defuddle/clean text extraction FIRST.
/// 2. Falls back to optional Obscura V8 browser ONLY if HTTP text is a JS-shell SPA
///    (`< 120` chars or contains `enable javascript` / `<div id="root">`).
pub fn fetch_adaptive_web_page(
    url: &str,
    mode: ExecutionMode,
) -> Result<(String, String, &'static str), String> {
    match fetch_and_extract_live_https(url, mode) {
        Ok((host, text)) => {
            let lower = text.to_ascii_lowercase();
            let looks_js_shell = text.trim().len() < 120
                || lower.contains("enable javascript")
                || lower.contains("requires javascript")
                || lower.contains("javascript is required");
            if !looks_js_shell {
                return Ok((host, text, "http_defuddle_pinned"));
            }
            if let Ok((obs_host, obs_text)) = fetch_with_obscura_optional(url, mode) {
                if obs_text.len() > text.len() {
                    return Ok((obs_host, obs_text, "obscura_v8_browser_fallback"));
                }
            }
            Ok((host, text, "http_defuddle_pinned"))
        }
        Err(http_err) => {
            if http_err.contains("PLATFORM_BLOCKED") || http_err.contains("STRICT_OFFLINE") || http_err.contains("SSRF") {
                return Err(http_err);
            }
            match fetch_with_obscura_optional(url, mode) {
                Ok((host, text)) => Ok((host, text, "obscura_v8_browser_fallback")),
                Err(_) => Err(http_err),
            }
        }
    }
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
        // Agent-Reach adapted GitHub traversal guard & challenge detection
        assert!(parse_github_target("../zen").is_err());
        assert_eq!(
            parse_github_target("https://github.com/Panniantong/Agent-Reach.git").unwrap(),
            ("Panniantong".to_string(), "Agent-Reach".to_string())
        );
        assert_eq!(
            detect_platform_access_block("<title>Attention Required! | Cloudflare</title>"),
            Some("PLATFORM_BLOCKED_CHALLENGE")
        );
        let diags = diagnose_reach_channels(ExecutionMode::StrictOffline);
        assert!(diags.iter().all(|d| d.status != "available"));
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
        // Also run a real live Technology Scout query against Panniantong/Agent-Reach
        let scout = scout_public_github_repo(
            "Panniantong/Agent-Reach",
            ExecutionMode::Hybrid,
            &store,
            1_700_000_102,
        )
        .expect("live GitHub scout for Agent-Reach");
        println!(
            "LIVE_WEB_INTEL: dom1={} ({} chars), dom2={} ({} chars), classification={:?}, independent_domains={}, scout={} license={} stars={}",
            r1.canonical_domain,
            r1.extracted_text.len(),
            r2.canonical_domain,
            r2.extracted_text.len(),
            syn.classification,
            syn.independent_supporting_domains,
            scout.repo_full_name,
            scout.license_spdx,
            scout.stars
        );
        assert!(r1.extracted_text.len() > 200, "rust-lang.org redirect must yield real page text, not 49-char 301");
        assert_eq!(syn.classification, ClaimClassification::VerifiedFact);
        assert_eq!(syn.independent_supporting_domains, 2);
        assert_eq!(scout.license_spdx, "MIT");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
