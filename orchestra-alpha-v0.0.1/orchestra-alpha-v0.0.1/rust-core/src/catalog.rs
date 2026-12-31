// SPDX-License-Identifier: Apache-2.0
//! Phase D — On-Demand Searchable Universal Tool, MCP, Skill & App Catalog.
//!
//! Queries Orchestra's machine-readable registries (`MCP-SERVER-REGISTRY.json`,
//! `UNIVERSAL-TOOL-REGISTRY.json`, `SKILL-REGISTRY.json`) on demand and returns
//! only top-K relevant entries so thousands of schemas never bloat agent context.

#![allow(dead_code)]

use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CatalogHit {
    pub kind: String,
    pub name: String,
    pub category: String,
    pub url: String,
    pub description: String,
    pub score: usize,
}

fn score_entry(tokens: &[String], name: &str, cat: &str, desc: &str) -> usize {
    let n = name.to_lowercase();
    let c = cat.to_lowercase();
    let d = desc.to_lowercase();
    let mut score = 0usize;
    for t in tokens {
        if n == *t {
            score += 10;
        } else if n.contains(t) {
            score += 5;
        }
        if c.contains(t) {
            score += 3;
        }
        if d.contains(t) {
            score += 2;
        }
    }
    score
}

fn scan_array(
    arr: &[Value],
    kind: &str,
    tokens: &[String],
    hits: &mut Vec<CatalogHit>,
) {
    for item in arr {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let cat = item.get("category").and_then(Value::as_str).unwrap_or("");
        let desc = item.get("description").and_then(Value::as_str).unwrap_or("");
        let url = item.get("url").and_then(Value::as_str).unwrap_or("");
        let s = score_entry(tokens, name, cat, desc);
        if s > 0 {
            hits.push(CatalogHit {
                kind: kind.to_string(),
                name: name.to_string(),
                category: cat.to_string(),
                url: url.to_string(),
                description: desc.to_string(),
                score: s,
            });
        }
    }
}

pub fn search_catalogs(
    research_dir: &Path,
    query: &str,
    kind_filter: &str,
    limit: usize,
) -> Result<Value, String> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() {
        return Err("catalog search query must not be empty".into());
    }
    let mut hits = Vec::new();
    let mut scanned = 0usize;

    let want = |k: &str| kind_filter == "all" || kind_filter == k;

    if want("mcp") {
        let p = research_dir.join("MCP-SERVER-REGISTRY.json");
        if p.is_file() {
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(arr) = v.get("servers").and_then(Value::as_array) {
                        scanned += arr.len();
                        scan_array(arr, "mcp", &tokens, &mut hits);
                    }
                }
            }
        }
    }
    if want("tool") || want("app") {
        let p = research_dir.join("UNIVERSAL-TOOL-REGISTRY.json");
        if p.is_file() {
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if want("tool") {
                        if let Some(arr) = v.get("tools").and_then(Value::as_array) {
                            scanned += arr.len();
                            scan_array(arr, "tool", &tokens, &mut hits);
                        }
                    }
                    if want("app") {
                        if let Some(arr) = v.get("applications").and_then(Value::as_array) {
                            scanned += arr.len();
                            scan_array(arr, "app", &tokens, &mut hits);
                        }
                    }
                }
            }
        }
    }
    if want("skill") {
        let p = research_dir.join("SKILL-REGISTRY.json");
        if p.is_file() {
            if let Ok(raw) = fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                    if let Some(arr) = v.get("skills").and_then(Value::as_array) {
                        scanned += arr.len();
                        scan_array(arr, "skill", &tokens, &mut hits);
                    }
                }
            }
        }
    }

    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.name.cmp(&b.name)));
    let total_matches = hits.len();
    hits.truncate(limit.clamp(1, 50));

    let items: Vec<Value> = hits
        .into_iter()
        .map(|h| {
            json!({
                "kind": h.kind,
                "name": h.name,
                "category": h.category,
                "url": h.url,
                "description": h.description,
                "score": h.score
            })
        })
        .collect();

    Ok(json!({
        "query": query,
        "kind": kind_filter,
        "entries_scanned": scanned,
        "total_matches": total_matches,
        "returned": items.len(),
        "security_note": "Catalog entries are unactivated metadata; Skill Shield & explicit approval required before activation.",
        "results": items
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_search_returns_ranked_top_k_without_context_bloat() {
        let dir = std::env::temp_dir().join(format!("orch-cat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("MCP-SERVER-REGISTRY.json"),
            json!({
                "servers": [
                    {"name": "sqlite-mcp", "category": "Databases", "url": "https://example.invalid/sqlite", "description": "Local SQLite vector and FTS5 server"},
                    {"name": "weather-mcp", "category": "Weather", "url": "https://example.invalid/weather", "description": "Forecast API"}
                ]
            })
            .to_string(),
        )
        .unwrap();
        let out = search_catalogs(&dir, "sqlite vector", "mcp", 5).unwrap();
        assert_eq!(out["entries_scanned"], 2);
        assert_eq!(out["returned"], 1);
        assert_eq!(out["results"][0]["name"], "sqlite-mcp");
        let _ = fs::remove_dir_all(&dir);
    }
}
