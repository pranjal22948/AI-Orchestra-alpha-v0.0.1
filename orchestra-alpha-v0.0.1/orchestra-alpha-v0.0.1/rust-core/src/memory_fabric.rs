// SPDX-License-Identifier: Apache-2.0
//! Orchestra Memory Fabric — lightweight, DeepSeek 3FS-inspired tiered inference cache.
//!
//! Honest tier boundaries:
//! - L1 (GPU VRAM) & L2 (System RAM): owned by the inference engine (not faked here).
//! - L3 (Local SSD/NVMe): managed persistently by this module under the configured
//!   `Memory-Fabric` directory (default `D:\AI-Orchestra-Data\Memory-Fabric` on Windows).
//! - L4 (Remote storage): optional/disabled by default.
//!
//! Metadata is stored separately from payload blobs, protected by an exclusive `fs2`
//! lock and atomic `.tmp`/`.bak` swap. Application-level caches are explicitly labeled
//! by `cache_kind` and are never misrepresented as GPU KV-cache reuse.

use crate::storage::{self, StorageConfig, StorageOpKind};
use fs2::FileExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024; // 64 MiB per payload safety cap

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheKey {
    pub model_id: String,
    pub model_revision: String,
    pub quantization: String,
    pub tokenizer_id: String,
    pub backend: String,
    /// One of: `prompt_prefix`, `kv_snapshot`, `verified_response`.
    pub cache_kind: String,
    pub context_hash: String,
    /// Isolation scope (session/workspace/user) to prevent cross-session leakage.
    pub scope: String,
}

impl CacheKey {
    pub fn digest_hex(&self) -> String {
        let canonical = json!({
            "model_id": self.model_id,
            "model_revision": self.model_revision,
            "quantization": self.quantization,
            "tokenizer_id": self.tokenizer_id,
            "backend": self.backend,
            "cache_kind": self.cache_kind,
            "context_hash": self.context_hash,
            "scope": self.scope,
        });
        let mut h = Sha256::new();
        h.update(canonical.to_string().as_bytes());
        format!("{:x}", h.finalize())
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, val) in [
            ("model_id", &self.model_id),
            ("model_revision", &self.model_revision),
            ("quantization", &self.quantization),
            ("tokenizer_id", &self.tokenizer_id),
            ("backend", &self.backend),
            ("cache_kind", &self.cache_kind),
            ("context_hash", &self.context_hash),
            ("scope", &self.scope),
        ] {
            if val.trim().is_empty() || val.len() > 256 || val.chars().any(char::is_control) {
                return Err(format!("invalid cache key field: {name}"));
            }
        }
        if !matches!(
            self.cache_kind.as_str(),
            "prompt_prefix" | "kv_snapshot" | "verified_response"
        ) {
            return Err(
                "cache_kind must be prompt_prefix, kv_snapshot, or verified_response".into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct IndexEntry {
    key_hash: String,
    model_id: String,
    model_revision: String,
    quantization: String,
    tokenizer_id: String,
    backend: String,
    cache_kind: String,
    scope: String,
    payload_sha256: String,
    size_bytes: u64,
    created_at: u64,
    last_accessed_at: u64,
    expires_at: u64,
    access_count: u64,
    is_kv_native: bool,
}

impl IndexEntry {
    fn to_json(&self) -> Value {
        json!({
            "key_hash": self.key_hash,
            "model_id": self.model_id,
            "model_revision": self.model_revision,
            "quantization": self.quantization,
            "tokenizer_id": self.tokenizer_id,
            "backend": self.backend,
            "cache_kind": self.cache_kind,
            "scope": self.scope,
            "payload_sha256": self.payload_sha256,
            "size_bytes": self.size_bytes,
            "created_at": self.created_at,
            "last_accessed_at": self.last_accessed_at,
            "expires_at": self.expires_at,
            "access_count": self.access_count,
            "is_kv_native": self.is_kv_native,
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        Some(Self {
            key_hash: v.get("key_hash")?.as_str()?.to_string(),
            model_id: v.get("model_id")?.as_str()?.to_string(),
            model_revision: v.get("model_revision")?.as_str()?.to_string(),
            quantization: v.get("quantization")?.as_str()?.to_string(),
            tokenizer_id: v.get("tokenizer_id")?.as_str()?.to_string(),
            backend: v.get("backend")?.as_str()?.to_string(),
            cache_kind: v.get("cache_kind")?.as_str()?.to_string(),
            scope: v.get("scope")?.as_str()?.to_string(),
            payload_sha256: v.get("payload_sha256")?.as_str()?.to_string(),
            size_bytes: v.get("size_bytes")?.as_u64()?,
            created_at: v.get("created_at")?.as_u64()?,
            last_accessed_at: v.get("last_accessed_at")?.as_u64()?,
            expires_at: v.get("expires_at")?.as_u64()?,
            access_count: v.get("access_count")?.as_u64()?,
            is_kv_native: v
                .get("is_kv_native")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
    }
}

#[derive(Default)]
struct FabricIndex {
    entries: BTreeMap<String, IndexEntry>,
    hits: u64,
    misses: u64,
    evictions: u64,
    corruption_rejections: u64,
}

impl FabricIndex {
    fn total_bytes(&self) -> u64 {
        self.entries
            .values()
            .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes))
    }

    fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        for (k, v) in &self.entries {
            map.insert(k.clone(), v.to_json());
        }
        json!({
            "schema": "orchestra-memory-fabric-index/2.0",
            "hits": self.hits,
            "misses": self.misses,
            "evictions": self.evictions,
            "corruption_rejections": self.corruption_rejections,
            "entries": map,
        })
    }

    fn from_json(v: &Value) -> Self {
        let mut idx = Self {
            hits: v.get("hits").and_then(Value::as_u64).unwrap_or(0),
            misses: v.get("misses").and_then(Value::as_u64).unwrap_or(0),
            evictions: v.get("evictions").and_then(Value::as_u64).unwrap_or(0),
            corruption_rejections: v
                .get("corruption_rejections")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            entries: BTreeMap::new(),
        };
        if let Some(obj) = v.get("entries").and_then(Value::as_object) {
            for (k, ev) in obj {
                if let Some(entry) = IndexEntry::from_json(ev) {
                    idx.entries.insert(k.clone(), entry);
                }
            }
        }
        idx
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

pub struct MemoryFabric {
    root: PathBuf,
    max_bytes: u64,
    default_ttl_secs: u64,
}

impl MemoryFabric {
    pub fn new(root: PathBuf, max_bytes: u64, default_ttl_secs: u64) -> Self {
        Self {
            root,
            max_bytes: max_bytes.max(1024),
            default_ttl_secs: default_ttl_secs.max(1),
        }
    }

    #[allow(dead_code)]
    pub fn from_storage(cfg: &StorageConfig) -> Self {
        Self::new(
            cfg.memory_fabric_dir.clone(),
            cfg.max_cache_bytes,
            cfg.cache_ttl_secs,
        )
    }

    fn meta_dir(&self) -> PathBuf {
        self.root.join("metadata")
    }

    fn payloads_dir(&self) -> PathBuf {
        self.root.join("payloads")
    }

    fn index_path(&self) -> PathBuf {
        self.meta_dir().join("index.json")
    }

    fn lock_path(&self) -> PathBuf {
        self.meta_dir().join("index.lock")
    }

    fn payload_path(&self, key_hash: &str) -> PathBuf {
        self.payloads_dir().join(format!("{key_hash}.bin"))
    }

    fn ensure_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(self.meta_dir())
            .map_err(|e| format!("failed to create metadata dir: {e}"))?;
        fs::create_dir_all(self.payloads_dir())
            .map_err(|e| format!("failed to create payloads dir: {e}"))?;
        Ok(())
    }

    fn with_locked_index<T, F>(&self, mutate: bool, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut FabricIndex) -> Result<T, String>,
    {
        self.ensure_dirs()?;
        let lock_file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(self.lock_path())
            .map_err(|e| format!("failed to open memory-fabric lock: {e}"))?;
        lock_file
            .lock_exclusive()
            .map_err(|e| format!("failed to lock memory-fabric index: {e}"))?;

        let idx_path = self.index_path();
        let mut idx = if idx_path.exists() {
            let mut file = File::open(&idx_path)
                .map_err(|e| format!("failed to read memory-fabric index: {e}"))?;
            let mut raw = String::new();
            let _ = file.seek(SeekFrom::Start(0));
            file.read_to_string(&mut raw)
                .map_err(|e| format!("failed to read index content: {e}"))?;
            serde_json::from_str::<Value>(&raw)
                .map(|v| FabricIndex::from_json(&v))
                .unwrap_or_default()
        } else {
            FabricIndex::default()
        };

        let result = f(&mut idx);
        if mutate {
            let payload = serde_json::to_string_pretty(&idx.to_json())
                .map_err(|e| format!("failed to serialize memory-fabric index: {e}"))?;
            storage::atomic_write_bytes(&idx_path, payload.as_bytes())?;
        }
        let _ = lock_file.unlock();
        result
    }

    fn evict_expired_and_over_budget(&self, idx: &mut FabricIndex, incoming_bytes: u64, now: u64) {
        let expired: Vec<String> = idx
            .entries
            .iter()
            .filter(|(_, e)| e.expires_at <= now)
            .map(|(k, _)| k.clone())
            .collect();
        for k in expired {
            idx.entries.remove(&k);
            let _ = fs::remove_file(self.payload_path(&k));
            idx.evictions = idx.evictions.saturating_add(1);
        }

        while idx.total_bytes().saturating_add(incoming_bytes) > self.max_bytes
            && !idx.entries.is_empty()
        {
            let Some(victim) = idx
                .entries
                .values()
                .min_by_key(|e| (e.last_accessed_at, e.created_at))
                .map(|e| e.key_hash.clone())
            else {
                break;
            };
            idx.entries.remove(&victim);
            let _ = fs::remove_file(self.payload_path(&victim));
            idx.evictions = idx.evictions.saturating_add(1);
        }
    }

    pub fn put(
        &self,
        key: &CacheKey,
        payload: &[u8],
        ttl_secs: Option<u64>,
        storage_cfg: Option<&StorageConfig>,
    ) -> Result<Value, String> {
        key.validate()?;
        let size = payload.len() as u64;
        if size > MAX_ENTRY_BYTES || size > self.max_bytes {
            return Err(format!(
                "payload size {size} exceeds memory-fabric limit (max_entry={MAX_ENTRY_BYTES}, budget={})",
                self.max_bytes
            ));
        }
        if let Some(cfg) = storage_cfg {
            let guard =
                storage::evaluate_volume_guard(cfg, StorageOpKind::CacheWrite, &self.root, size);
            if !guard.allowed {
                return Err(guard.explanation);
            }
        }
        let key_hash = key.digest_hex();
        let digest = sha256_hex(payload);
        let now = now_secs();
        let ttl = ttl_secs.unwrap_or(self.default_ttl_secs).max(1);

        self.with_locked_index(true, |idx| {
            self.evict_expired_and_over_budget(idx, size, now);
            let blob_path = self.payload_path(&key_hash);
            storage::atomic_write_bytes(&blob_path, payload)?;
            let entry = IndexEntry {
                key_hash: key_hash.clone(),
                model_id: key.model_id.clone(),
                model_revision: key.model_revision.clone(),
                quantization: key.quantization.clone(),
                tokenizer_id: key.tokenizer_id.clone(),
                backend: key.backend.clone(),
                cache_kind: key.cache_kind.clone(),
                scope: key.scope.clone(),
                payload_sha256: digest.clone(),
                size_bytes: size,
                created_at: now,
                last_accessed_at: now,
                expires_at: now.saturating_add(ttl),
                access_count: 0,
                is_kv_native: key.cache_kind == "kv_snapshot",
            };
            idx.entries.insert(key_hash.clone(), entry);
            Ok(json!({
                "stored": true,
                "key_hash": key_hash,
                "payload_sha256": digest,
                "size_bytes": size,
                "cache_kind": key.cache_kind,
                "is_kv_native": key.cache_kind == "kv_snapshot",
                "total_bytes": idx.total_bytes(),
                "budget_bytes": self.max_bytes,
                "evictions": idx.evictions,
            }))
        })
    }

    pub fn get(&self, key: &CacheKey) -> Result<Option<Vec<u8>>, String> {
        key.validate()?;
        let key_hash = key.digest_hex();
        let now = now_secs();

        self.with_locked_index(true, |idx| {
            let Some(entry) = idx.entries.get(&key_hash).cloned() else {
                idx.misses = idx.misses.saturating_add(1);
                return Ok(None);
            };
            if entry.expires_at <= now {
                idx.entries.remove(&key_hash);
                let _ = fs::remove_file(self.payload_path(&key_hash));
                idx.evictions = idx.evictions.saturating_add(1);
                idx.misses = idx.misses.saturating_add(1);
                return Ok(None);
            }
            let blob_path = self.payload_path(&key_hash);
            let Ok(bytes) = fs::read(&blob_path) else {
                idx.entries.remove(&key_hash);
                idx.corruption_rejections = idx.corruption_rejections.saturating_add(1);
                idx.misses = idx.misses.saturating_add(1);
                return Ok(None);
            };
            if sha256_hex(&bytes) != entry.payload_sha256 {
                // Quarantine corrupted payload and never serve it.
                idx.entries.remove(&key_hash);
                let _ = fs::remove_file(&blob_path);
                idx.corruption_rejections = idx.corruption_rejections.saturating_add(1);
                idx.misses = idx.misses.saturating_add(1);
                return Ok(None);
            }
            if let Some(e) = idx.entries.get_mut(&key_hash) {
                e.last_accessed_at = now;
                e.access_count = e.access_count.saturating_add(1);
            }
            idx.hits = idx.hits.saturating_add(1);
            Ok(Some(bytes))
        })
    }

    pub fn delete(&self, key_hash: &str) -> Result<bool, String> {
        self.with_locked_index(true, |idx| {
            let removed = idx.entries.remove(key_hash).is_some();
            let _ = fs::remove_file(self.payload_path(key_hash));
            Ok(removed)
        })
    }

    pub fn evict(&self) -> Result<Value, String> {
        let now = now_secs();
        self.with_locked_index(true, |idx| {
            let before = idx.entries.len();
            self.evict_expired_and_over_budget(idx, 0, now);
            let after = idx.entries.len();
            Ok(json!({
                "evicted": before.saturating_sub(after),
                "remaining_entries": after,
                "total_bytes": idx.total_bytes(),
                "budget_bytes": self.max_bytes,
            }))
        })
    }

    pub fn verify_all(&self) -> Result<Value, String> {
        self.with_locked_index(false, |idx| {
            let mut valid = 0u64;
            let mut invalid = Vec::new();
            for (k, e) in &idx.entries {
                let p = self.payload_path(k);
                match fs::read(&p) {
                    Ok(bytes) if sha256_hex(&bytes) == e.payload_sha256 => valid += 1,
                    Ok(_) => invalid.push(json!({"key_hash": k, "reason": "sha256_mismatch"})),
                    Err(_) => invalid.push(json!({"key_hash": k, "reason": "missing_payload"})),
                }
            }
            Ok(json!({
                "valid_entries": valid,
                "invalid_entries": invalid,
                "all_valid": invalid.is_empty(),
            }))
        })
    }

    pub fn status(&self) -> Result<Value, String> {
        self.with_locked_index(false, |idx| {
            let total = idx.total_bytes();
            let lookups = idx.hits.saturating_add(idx.misses);
            let hit_rate = if lookups > 0 {
                idx.hits as f64 / lookups as f64
            } else {
                0.0
            };
            Ok(json!({
                "memory_fabric": "orchestra-memory-fabric/2.0",
                "root": self.root.to_string_lossy(),
                "tiers": {
                    "L1_vram": "engine-managed (no fictional transfers)",
                    "L2_ram": "engine-managed (no fictional transfers)",
                    "L3_ssd": "active-bounded-persistent",
                    "L4_remote": "disabled",
                },
                "entries": idx.entries.len(),
                "total_bytes": total,
                "budget_bytes": self.max_bytes,
                "hits": idx.hits,
                "misses": idx.misses,
                "hit_rate": hit_rate,
                "evictions": idx.evictions,
                "corruption_rejections": idx.corruption_rejections,
                "backend_cache_notes": {
                    "llama_cpp": "Supports prompt/KV reuse via engine flags; Orchestra does not claim cross-model KV transfer.",
                    "ollama": "Manages internal runner KV cache; external serialization is not exposed.",
                    "opencode": "Application-level verified response/prefix caching only."
                }
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "orch-mf-{tag}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn key(model: &str, quant: &str, scope: &str, kind: &str) -> CacheKey {
        CacheKey {
            model_id: model.into(),
            model_revision: "rev1".into(),
            quantization: quant.into(),
            tokenizer_id: "qwen3".into(),
            backend: "llama.cpp".into(),
            cache_kind: kind.into(),
            context_hash: "abc123".into(),
            scope: scope.into(),
        }
    }

    #[test]
    fn memory_fabric_hit_miss_isolation_and_tamper_rejection() {
        let root = temp_root("iso");
        let mf = MemoryFabric::new(root.clone(), 4096, 3600);
        let k1 = key("qwen3-8b", "Q4_K_M", "sess-1", "prompt_prefix");
        let k_other_quant = key("qwen3-8b", "Q8_0", "sess-1", "prompt_prefix");
        let k_other_scope = key("qwen3-8b", "Q4_K_M", "sess-2", "prompt_prefix");

        mf.put(&k1, b"prefix-bytes", None, None).unwrap();
        assert_eq!(
            mf.get(&k1).unwrap().as_deref(),
            Some(b"prefix-bytes".as_slice())
        );
        assert!(mf.get(&k_other_quant).unwrap().is_none());
        assert!(mf.get(&k_other_scope).unwrap().is_none());

        // Tamper payload on disk and ensure corruption is rejected & quarantined.
        let blob = root
            .join("payloads")
            .join(format!("{}.bin", k1.digest_hex()));
        fs::write(&blob, b"CORRUPTED!!").unwrap();
        assert!(mf.get(&k1).unwrap().is_none());
        let status = mf.status().unwrap();
        assert_eq!(status["corruption_rejections"], 1);
        assert_eq!(status["entries"], 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn memory_fabric_bounded_eviction_and_delete() {
        let root = temp_root("evict");
        let mf = MemoryFabric::new(root.clone(), 1024, 3600);
        let k1 = key("m1", "Q4", "s1", "verified_response");
        let k2 = key("m2", "Q4", "s1", "verified_response");
        mf.put(&k1, &[1u8; 600], None, None).unwrap();
        mf.put(&k2, &[2u8; 600], None, None).unwrap();

        let status = mf.status().unwrap();
        assert_eq!(status["entries"], 1);
        assert!(status["evictions"].as_u64().unwrap() >= 1);
        assert!(mf.get(&k1).unwrap().is_none());
        assert_eq!(mf.get(&k2).unwrap().unwrap().len(), 600);
        assert!(mf.delete(&k2.digest_hex()).unwrap());
        assert_eq!(mf.status().unwrap()["entries"], 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn memory_fabric_verify_all_detects_missing_blob() {
        let root = temp_root("verify");
        let mf = MemoryFabric::new(root.clone(), 4096, 3600);
        let k = key("m1", "Q4", "s1", "prompt_prefix");
        mf.put(&k, b"hello", None, None).unwrap();
        assert_eq!(mf.verify_all().unwrap()["all_valid"], true);
        let _ = fs::remove_file(
            std::path::Path::new(&root)
                .join("payloads")
                .join(format!("{}.bin", k.digest_hex())),
        );
        assert_eq!(mf.verify_all().unwrap()["all_valid"], false);
        let _ = fs::remove_dir_all(&root);
    }
}
