// SPDX-License-Identifier: Apache-2.0
//! Safe, bounded, zero-extra-dependency GGUF v2/v3 metadata header reader.
//!
//! Security invariants:
//! - Rejects unsupported versions, bad magic bytes, and truncated headers.
//! - Enforces hard upper bounds on kv_count, tensor_count, string lengths, and
//!   array lengths so untrusted files can never trigger OOM allocations or
//!   integer overflows.
//! - Skips large metadata arrays (e.g. tokenizer vocab lists) without allocating.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{self, Read, Seek, SeekFrom};

pub const GGUF_MAGIC: &[u8; 4] = b"GGUF";
pub const MAX_KV_ENTRIES: u64 = 16_384;
pub const MAX_TENSORS: u64 = 100_000;
pub const MAX_STRING_BYTES: u64 = 1_048_576; // 1 MiB
pub const MAX_ARRAY_LEN: u64 = 1_048_576;
pub const MAX_NESTED_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct GgufSummary {
    pub version: u32,
    pub tensor_count: u64,
    pub kv_count: u64,
    pub architecture: Option<String>,
    pub name: Option<String>,
    pub block_count: Option<u64>,
    pub context_length: Option<u64>,
    pub embedding_length: Option<u64>,
    pub kv_heads: Option<u64>,
    pub expert_count: Option<u64>,
    pub expert_used_count: Option<u64>,
    pub tokenizer_model: Option<String>,
    pub scalar_metadata: BTreeMap<String, Value>,
}

impl GgufSummary {
    pub fn to_json(&self) -> Value {
        json!({
            "version": self.version,
            "tensor_count": self.tensor_count,
            "kv_count": self.kv_count,
            "architecture": self.architecture,
            "name": self.name,
            "block_count": self.block_count,
            "context_length": self.context_length,
            "embedding_length": self.embedding_length,
            "kv_heads": self.kv_heads,
            "expert_count": self.expert_count,
            "expert_used_count": self.expert_used_count,
            "tokenizer_model": self.tokenizer_model,
        })
    }
}

fn read_u32_le<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)
        .map_err(|e| format!("truncated GGUF u32: {e}"))?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64_le<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)
        .map_err(|e| format!("truncated GGUF u64: {e}"))?;
    Ok(u64::from_le_bytes(b))
}

fn read_string<R: Read>(r: &mut R) -> Result<String, String> {
    let len = read_u64_le(r)?;
    if len > MAX_STRING_BYTES {
        return Err(format!(
            "GGUF string length {len} exceeds safety limit {MAX_STRING_BYTES}"
        ));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)
        .map_err(|e| format!("truncated GGUF string: {e}"))?;
    String::from_utf8(buf).map_err(|e| format!("invalid UTF-8 in GGUF string: {e}"))
}

fn skip_bytes<R: Read + Seek>(r: &mut R, n: u64) -> Result<(), String> {
    let offset = i64::try_from(n).map_err(|_| format!("GGUF skip overflow: {n}"))?;
    r.seek(SeekFrom::Current(offset))
        .map_err(|e| format!("truncated GGUF payload while skipping {n} bytes: {e}"))?;
    Ok(())
}

fn scalar_byte_size(vtype: u32) -> Option<u64> {
    match vtype {
        0 | 1 | 7 => Some(1), // u8, i8, bool
        2 | 3 => Some(2),     // u16, i16
        4..=6 => Some(4),     // u32, i32, f32
        10..=12 => Some(8),   // u64, i64, f64
        _ => None,
    }
}

fn read_or_skip_value<R: Read + Seek>(
    r: &mut R,
    vtype: u32,
    keep_scalar: bool,
    depth: usize,
) -> Result<Option<Value>, String> {
    if depth > MAX_NESTED_DEPTH {
        return Err("GGUF metadata nesting exceeds safety limit".to_string());
    }
    match vtype {
        0 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF u8: {e}"))?;
            Ok(keep_scalar.then(|| json!(b[0])))
        }
        1 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF i8: {e}"))?;
            Ok(keep_scalar.then(|| json!(b[0] as i8)))
        }
        2 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF u16: {e}"))?;
            Ok(keep_scalar.then(|| json!(u16::from_le_bytes(b))))
        }
        3 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF i16: {e}"))?;
            Ok(keep_scalar.then(|| json!(i16::from_le_bytes(b))))
        }
        4 => {
            let v = read_u32_le(r)?;
            Ok(keep_scalar.then(|| json!(v)))
        }
        5 => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF i32: {e}"))?;
            Ok(keep_scalar.then(|| json!(i32::from_le_bytes(b))))
        }
        6 => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF f32: {e}"))?;
            let f = f32::from_le_bytes(b);
            Ok(keep_scalar.then(|| json!(f)))
        }
        7 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF bool: {e}"))?;
            Ok(keep_scalar.then(|| json!(b[0] != 0)))
        }
        8 => {
            if keep_scalar {
                let s = read_string(r)?;
                Ok(Some(json!(s)))
            } else {
                let len = read_u64_le(r)?;
                if len > MAX_STRING_BYTES {
                    return Err(format!(
                        "GGUF string length {len} exceeds safety limit {MAX_STRING_BYTES}"
                    ));
                }
                skip_bytes(r, len)?;
                Ok(None)
            }
        }
        9 => {
            let elem_type = read_u32_le(r)?;
            let count = read_u64_le(r)?;
            if count > MAX_ARRAY_LEN {
                return Err(format!(
                    "GGUF array length {count} exceeds safety limit {MAX_ARRAY_LEN}"
                ));
            }
            if let Some(sz) = scalar_byte_size(elem_type) {
                let total = count
                    .checked_mul(sz)
                    .ok_or_else(|| "GGUF array byte-size overflow".to_string())?;
                skip_bytes(r, total)?;
            } else {
                for _ in 0..count {
                    let _ = read_or_skip_value(r, elem_type, false, depth + 1)?;
                }
            }
            Ok(None)
        }
        10 => {
            let v = read_u64_le(r)?;
            Ok(keep_scalar.then(|| json!(v)))
        }
        11 => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF i64: {e}"))?;
            Ok(keep_scalar.then(|| json!(i64::from_le_bytes(b))))
        }
        12 => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)
                .map_err(|e| format!("truncated GGUF f64: {e}"))?;
            let f = f64::from_le_bytes(b);
            Ok(keep_scalar.then(|| json!(f)))
        }
        other => Err(format!("unsupported GGUF metadata value type {other}")),
    }
}

/// Read and validate a GGUF v2/v3 header from any seekable reader.
pub fn read_gguf_summary<R: Read + Seek>(r: &mut R) -> Result<GgufSummary, String> {
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic)
        .map_err(|e| format!("failed to read GGUF magic: {e}"))?;
    if &magic != GGUF_MAGIC {
        return Err("invalid GGUF magic header".to_string());
    }
    let version = read_u32_le(r)?;
    if version != 2 && version != 3 {
        return Err(format!(
            "unsupported GGUF version {version} (expected 2 or 3)"
        ));
    }
    let tensor_count = read_u64_le(r)?;
    if tensor_count > MAX_TENSORS {
        return Err(format!(
            "GGUF tensor_count {tensor_count} exceeds safety limit {MAX_TENSORS}"
        ));
    }
    let kv_count = read_u64_le(r)?;
    if kv_count > MAX_KV_ENTRIES {
        return Err(format!(
            "GGUF kv_count {kv_count} exceeds safety limit {MAX_KV_ENTRIES}"
        ));
    }

    let mut scalars = BTreeMap::new();
    for _ in 0..kv_count {
        let key = read_string(r)?;
        let vtype = read_u32_le(r)?;
        let keep = vtype != 9;
        if let Some(val) = read_or_skip_value(r, vtype, keep, 0)? {
            scalars.insert(key, val);
        }
    }

    let architecture = scalars
        .get("general.architecture")
        .and_then(Value::as_str)
        .map(str::to_string);
    let arch_u64 = |suffix: &str| {
        architecture.as_ref().and_then(|arch| {
            let full = format!("{arch}.{suffix}");
            scalars.get(&full).and_then(Value::as_u64)
        })
    };

    Ok(GgufSummary {
        version,
        tensor_count,
        kv_count,
        name: scalars
            .get("general.name")
            .and_then(Value::as_str)
            .map(str::to_string),
        block_count: arch_u64("block_count"),
        context_length: arch_u64("context_length"),
        embedding_length: arch_u64("embedding_length"),
        kv_heads: arch_u64("attention.head_count_kv"),
        expert_count: arch_u64("expert_count"),
        expert_used_count: arch_u64("expert_used_count"),
        tokenizer_model: scalars
            .get("tokenizer.ggml.model")
            .and_then(Value::as_str)
            .map(str::to_string),
        architecture,
        scalar_metadata: scalars,
    })
}

#[allow(dead_code)]
pub fn read_gguf_file(path: &std::path::Path) -> Result<GgufSummary, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open GGUF failed: {e}"))?;
    let mut buf = io::BufReader::new(&mut f);
    read_gguf_summary(&mut buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn push_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    #[test]
    fn parses_valid_gguf_v3_header_and_skips_array() {
        let mut buf = Vec::new();
        buf.extend_from_slice(GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes()); // version
        buf.extend_from_slice(&42u64.to_le_bytes()); // tensor_count
        buf.extend_from_slice(&6u64.to_le_bytes()); // kv_count

        push_str(&mut buf, "general.architecture");
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(&mut buf, "qwen3moe");

        push_str(&mut buf, "qwen3moe.block_count");
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&48u32.to_le_bytes());

        push_str(&mut buf, "qwen3moe.context_length");
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&131072u32.to_le_bytes());

        push_str(&mut buf, "qwen3moe.expert_count");
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&128u32.to_le_bytes());

        push_str(&mut buf, "qwen3moe.expert_used_count");
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&8u32.to_le_bytes());

        // Array of 4 f32 values should be skipped safely.
        push_str(&mut buf, "tokenizer.ggml.scores");
        buf.extend_from_slice(&9u32.to_le_bytes());
        buf.extend_from_slice(&6u32.to_le_bytes()); // f32
        buf.extend_from_slice(&4u64.to_le_bytes()); // count
        buf.extend_from_slice(&[0u8; 16]);

        let summary = read_gguf_summary(&mut Cursor::new(buf)).unwrap();
        assert_eq!(summary.version, 3);
        assert_eq!(summary.tensor_count, 42);
        assert_eq!(summary.architecture.as_deref(), Some("qwen3moe"));
        assert_eq!(summary.block_count, Some(48));
        assert_eq!(summary.context_length, Some(131072));
        assert_eq!(summary.expert_count, Some(128));
        assert_eq!(summary.expert_used_count, Some(8));
    }

    #[test]
    fn rejects_bad_magic_version_and_malicious_counts() {
        assert!(read_gguf_summary(&mut Cursor::new(b"NOPE\x03\0\0\0")).is_err());

        let mut bad_ver = Vec::new();
        bad_ver.extend_from_slice(GGUF_MAGIC);
        bad_ver.extend_from_slice(&99u32.to_le_bytes());
        bad_ver.extend_from_slice(&0u64.to_le_bytes());
        bad_ver.extend_from_slice(&0u64.to_le_bytes());
        assert!(read_gguf_summary(&mut Cursor::new(bad_ver)).is_err());

        let mut huge_kv = Vec::new();
        huge_kv.extend_from_slice(GGUF_MAGIC);
        huge_kv.extend_from_slice(&3u32.to_le_bytes());
        huge_kv.extend_from_slice(&1u64.to_le_bytes());
        huge_kv.extend_from_slice(&u64::MAX.to_le_bytes());
        assert!(read_gguf_summary(&mut Cursor::new(huge_kv)).is_err());

        let mut huge_str = Vec::new();
        huge_str.extend_from_slice(GGUF_MAGIC);
        huge_str.extend_from_slice(&3u32.to_le_bytes());
        huge_str.extend_from_slice(&0u64.to_le_bytes());
        huge_str.extend_from_slice(&1u64.to_le_bytes());
        huge_str.extend_from_slice(&u64::MAX.to_le_bytes());
        assert!(read_gguf_summary(&mut Cursor::new(huge_str)).is_err());
    }
}
