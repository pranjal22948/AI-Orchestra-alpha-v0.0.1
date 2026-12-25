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
use std::fmt;
use std::io::{self, Read, Seek, SeekFrom};

pub const GGUF_MAGIC: &[u8; 4] = b"GGUF";
pub const MAX_KV_ENTRIES: u64 = 16_384;
pub const MAX_TENSORS: u64 = 100_000;
pub const MAX_STRING_BYTES: u64 = 1_048_576; // 1 MiB
pub const MAX_ARRAY_LEN: u64 = 1_048_576;
pub const MAX_NESTED_DEPTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GgufError {
    InvalidMagic,
    UnsupportedVersion(u32),
    OversizedHeader {
        field: &'static str,
        count: u64,
        limit: u64,
    },
    Truncated(String),
    InvalidUtf8(String),
    NestingLimitExceeded(usize),
    UnsupportedValueType(u32),
    IntegerOverflow(&'static str),
    MalformedHeader(String),
    Io(String),
}

impl fmt::Display for GgufError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid GGUF magic header"),
            Self::UnsupportedVersion(v) => {
                write!(f, "unsupported GGUF version {v} (expected 2 or 3)")
            }
            Self::OversizedHeader {
                field,
                count,
                limit,
            } => {
                write!(f, "GGUF {field} {count} exceeds safety limit {limit}")
            }
            Self::Truncated(msg) => write!(f, "truncated GGUF header: {msg}"),
            Self::InvalidUtf8(msg) => write!(f, "invalid UTF-8 in GGUF string: {msg}"),
            Self::NestingLimitExceeded(depth) => {
                write!(
                    f,
                    "GGUF metadata nesting depth {depth} exceeds safety limit {MAX_NESTED_DEPTH}"
                )
            }
            Self::UnsupportedValueType(vt) => {
                write!(f, "unsupported GGUF metadata value type {vt}")
            }
            Self::IntegerOverflow(ctx) => write!(f, "GGUF integer overflow in {ctx}"),
            Self::MalformedHeader(msg) => write!(f, "malformed GGUF header: {msg}"),
            Self::Io(msg) => write!(f, "GGUF I/O error: {msg}"),
        }
    }
}

impl std::error::Error for GgufError {}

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
    pub head_dim: Option<u64>,
    pub expert_count: Option<u64>,
    pub expert_used_count: Option<u64>,
    pub tokenizer_model: Option<String>,
    pub file_type_id: Option<u32>,
    pub file_type: Option<String>,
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
            "head_dim": self.head_dim,
            "expert_count": self.expert_count,
            "expert_used_count": self.expert_used_count,
            "tokenizer_model": self.tokenizer_model,
            "file_type_id": self.file_type_id,
            "file_type": self.file_type,
        })
    }
}

pub fn map_gguf_file_type(ft: u32) -> String {
    match ft {
        0 => "F32".into(),
        1 => "F16".into(),
        2 => "Q4_0".into(),
        3 => "Q4_1".into(),
        7 => "Q8_0".into(),
        8 => "Q5_0".into(),
        9 => "Q5_1".into(),
        10 => "Q2_K".into(),
        11 => "Q3_K_S".into(),
        12 => "Q3_K_M".into(),
        13 => "Q3_K_L".into(),
        14 => "Q4_K_S".into(),
        15 => "Q4_K_M".into(),
        16 => "Q5_K_S".into(),
        17 => "Q5_K_M".into(),
        18 => "Q6_K".into(),
        19 => "IQ2_XXS".into(),
        20 => "IQ2_XS".into(),
        21 => "IQ3_XXS".into(),
        22 => "IQ1_S".into(),
        23 => "IQ4_NL".into(),
        24 => "IQ3_S".into(),
        25 => "IQ2_S".into(),
        26 => "IQ4_XS".into(),
        27 => "IQ1_M".into(),
        28 => "BF16".into(),
        29 => "Q4_0_4_4".into(),
        30 => "Q4_0_4_8".into(),
        31 => "Q4_0_8_8".into(),
        32 => "TQ1_0".into(),
        33 => "TQ2_0".into(),
        36 => "MXFP4".into(),
        other => format!("unknown({other})"),
    }
}

fn read_u32_le<R: Read>(r: &mut R) -> Result<u32, GgufError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)
        .map_err(|e| GgufError::Truncated(format!("u32: {e}")))?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64_le<R: Read>(r: &mut R) -> Result<u64, GgufError> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)
        .map_err(|e| GgufError::Truncated(format!("u64: {e}")))?;
    Ok(u64::from_le_bytes(b))
}

fn read_string<R: Read>(r: &mut R) -> Result<String, GgufError> {
    let len = read_u64_le(r)?;
    if len > MAX_STRING_BYTES {
        return Err(GgufError::OversizedHeader {
            field: "string_bytes",
            count: len,
            limit: MAX_STRING_BYTES,
        });
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)
        .map_err(|e| GgufError::Truncated(format!("string ({len} bytes): {e}")))?;
    String::from_utf8(buf).map_err(|e| GgufError::InvalidUtf8(e.to_string()))
}

fn skip_bytes<R: Read + Seek>(r: &mut R, n: u64, total_len: u64) -> Result<(), GgufError> {
    let cur = r
        .stream_position()
        .map_err(|e| GgufError::Io(e.to_string()))?;
    let target = cur
        .checked_add(n)
        .ok_or(GgufError::IntegerOverflow("skip_bytes"))?;
    if target > total_len {
        return Err(GgufError::Truncated(format!(
            "cannot skip {n} bytes from offset {cur} (stream length {total_len})"
        )));
    }
    let offset = i64::try_from(n).map_err(|_| GgufError::IntegerOverflow("skip offset"))?;
    r.seek(SeekFrom::Current(offset))
        .map_err(|e| GgufError::Truncated(format!("skip {n} bytes: {e}")))?;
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
    total_len: u64,
) -> Result<Option<Value>, GgufError> {
    if depth >= MAX_NESTED_DEPTH {
        return Err(GgufError::NestingLimitExceeded(depth + 1));
    }
    match vtype {
        0 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("u8: {e}")))?;
            Ok(keep_scalar.then(|| json!(b[0])))
        }
        1 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("i8: {e}")))?;
            Ok(keep_scalar.then(|| json!(b[0] as i8)))
        }
        2 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("u16: {e}")))?;
            Ok(keep_scalar.then(|| json!(u16::from_le_bytes(b))))
        }
        3 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("i16: {e}")))?;
            Ok(keep_scalar.then(|| json!(i16::from_le_bytes(b))))
        }
        4 => {
            let v = read_u32_le(r)?;
            Ok(keep_scalar.then(|| json!(v)))
        }
        5 => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("i32: {e}")))?;
            Ok(keep_scalar.then(|| json!(i32::from_le_bytes(b))))
        }
        6 => {
            let mut b = [0u8; 4];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("f32: {e}")))?;
            let f = f32::from_le_bytes(b);
            Ok(keep_scalar.then(|| json!(f)))
        }
        7 => {
            let mut b = [0u8; 1];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("bool: {e}")))?;
            Ok(keep_scalar.then(|| json!(b[0] != 0)))
        }
        8 => {
            if keep_scalar {
                let s = read_string(r)?;
                Ok(Some(json!(s)))
            } else {
                let len = read_u64_le(r)?;
                if len > MAX_STRING_BYTES {
                    return Err(GgufError::OversizedHeader {
                        field: "string_bytes",
                        count: len,
                        limit: MAX_STRING_BYTES,
                    });
                }
                skip_bytes(r, len, total_len)?;
                Ok(None)
            }
        }
        9 => {
            let elem_type = read_u32_le(r)?;
            let count = read_u64_le(r)?;
            if count > MAX_ARRAY_LEN {
                return Err(GgufError::OversizedHeader {
                    field: "array_len",
                    count,
                    limit: MAX_ARRAY_LEN,
                });
            }
            if let Some(sz) = scalar_byte_size(elem_type) {
                let total = count
                    .checked_mul(sz)
                    .ok_or(GgufError::IntegerOverflow("array_bytes"))?;
                skip_bytes(r, total, total_len)?;
            } else {
                for _ in 0..count {
                    let _ = read_or_skip_value(r, elem_type, false, depth + 1, total_len)?;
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
                .map_err(|e| GgufError::Truncated(format!("i64: {e}")))?;
            Ok(keep_scalar.then(|| json!(i64::from_le_bytes(b))))
        }
        12 => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)
                .map_err(|e| GgufError::Truncated(format!("f64: {e}")))?;
            let f = f64::from_le_bytes(b);
            Ok(keep_scalar.then(|| json!(f)))
        }
        other => Err(GgufError::UnsupportedValueType(other)),
    }
}

/// Read and validate a GGUF v2/v3 header from any seekable reader with typed errors.
pub fn read_gguf_summary_typed<R: Read + Seek>(r: &mut R) -> Result<GgufSummary, GgufError> {
    let start_pos = r
        .stream_position()
        .map_err(|e| GgufError::Io(e.to_string()))?;
    let total_len = r
        .seek(SeekFrom::End(0))
        .map_err(|e| GgufError::Io(e.to_string()))?;
    r.seek(SeekFrom::Start(start_pos))
        .map_err(|e| GgufError::Io(e.to_string()))?;

    let mut magic = [0u8; 4];
    r.read_exact(&mut magic)
        .map_err(|e| GgufError::Truncated(format!("magic: {e}")))?;
    if &magic != GGUF_MAGIC {
        return Err(GgufError::InvalidMagic);
    }
    let version = read_u32_le(r)?;
    if version != 2 && version != 3 {
        return Err(GgufError::UnsupportedVersion(version));
    }
    let tensor_count = read_u64_le(r)?;
    if tensor_count > MAX_TENSORS {
        return Err(GgufError::OversizedHeader {
            field: "tensor_count",
            count: tensor_count,
            limit: MAX_TENSORS,
        });
    }
    let kv_count = read_u64_le(r)?;
    if kv_count > MAX_KV_ENTRIES {
        return Err(GgufError::OversizedHeader {
            field: "kv_count",
            count: kv_count,
            limit: MAX_KV_ENTRIES,
        });
    }

    let mut scalars = BTreeMap::new();
    for _ in 0..kv_count {
        let key = read_string(r)?;
        if key.trim().is_empty() {
            return Err(GgufError::MalformedHeader(
                "empty GGUF metadata key".to_string(),
            ));
        }
        let vtype = read_u32_le(r)?;
        let keep = vtype != 9;
        if let Some(val) = read_or_skip_value(r, vtype, keep, 0, total_len)? {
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

    let embedding_length = arch_u64("embedding_length");
    let head_count = arch_u64("attention.head_count");
    let head_dim = arch_u64("attention.head_length")
        .or_else(|| arch_u64("attention.key_length"))
        .or_else(|| arch_u64("attention.value_length"))
        .or_else(|| match (embedding_length, head_count) {
            (Some(emb), Some(hc)) if emb > 0 && hc > 0 && emb % hc == 0 => Some(emb / hc),
            _ => None,
        });

    let file_type_id = match scalars.get("general.file_type") {
        None => None,
        Some(v) => {
            if let Some(u) = v.as_u64() {
                let id = u32::try_from(u).map_err(|_| {
                    GgufError::MalformedHeader(format!("general.file_type out of u32 range: {u}"))
                })?;
                Some(id)
            } else if let Some(i) = v.as_i64() {
                if i < 0 {
                    return Err(GgufError::MalformedHeader(format!(
                        "negative general.file_type: {i}"
                    )));
                }
                let id = u32::try_from(i).map_err(|_| {
                    GgufError::MalformedHeader(format!("general.file_type out of u32 range: {i}"))
                })?;
                Some(id)
            } else {
                return Err(GgufError::MalformedHeader(
                    "general.file_type is not an integer".to_string(),
                ));
            }
        }
    };
    let file_type = file_type_id.map(map_gguf_file_type);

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
        embedding_length,
        kv_heads: arch_u64("attention.head_count_kv"),
        head_dim,
        expert_count: arch_u64("expert_count"),
        expert_used_count: arch_u64("expert_used_count"),
        tokenizer_model: scalars
            .get("tokenizer.ggml.model")
            .and_then(Value::as_str)
            .map(str::to_string),
        file_type_id,
        file_type,
        architecture,
        scalar_metadata: scalars,
    })
}

/// Read and validate a GGUF v2/v3 header from any seekable reader.
pub fn read_gguf_summary<R: Read + Seek>(r: &mut R) -> Result<GgufSummary, String> {
    read_gguf_summary_typed(r).map_err(|e| e.to_string())
}

#[allow(dead_code)]
pub fn read_gguf_file_typed(path: &std::path::Path) -> Result<GgufSummary, GgufError> {
    let mut f = std::fs::File::open(path).map_err(|e| GgufError::Io(e.to_string()))?;
    let mut buf = io::BufReader::new(&mut f);
    read_gguf_summary_typed(&mut buf)
}

#[allow(dead_code)]
pub fn read_gguf_file(path: &std::path::Path) -> Result<GgufSummary, String> {
    read_gguf_file_typed(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn push_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn push_kv_u32(buf: &mut Vec<u8>, key: &str, val: u32) {
        push_str(buf, key);
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&val.to_le_bytes());
    }

    fn push_kv_str(buf: &mut Vec<u8>, key: &str, val: &str) {
        push_str(buf, key);
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_str(buf, val);
    }

    #[test]
    fn parses_valid_gguf_v3_header_head_dim_file_type_and_skips_array() {
        let mut buf = Vec::new();
        buf.extend_from_slice(GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes()); // version
        buf.extend_from_slice(&42u64.to_le_bytes()); // tensor_count
        buf.extend_from_slice(&9u64.to_le_bytes()); // kv_count

        push_kv_str(&mut buf, "general.architecture", "qwen3moe");
        push_kv_u32(&mut buf, "general.file_type", 15); // Q4_K_M
        push_kv_u32(&mut buf, "qwen3moe.block_count", 48);
        push_kv_u32(&mut buf, "qwen3moe.context_length", 131072);
        push_kv_u32(&mut buf, "qwen3moe.embedding_length", 2048);
        push_kv_u32(&mut buf, "qwen3moe.attention.head_count", 16);
        push_kv_u32(&mut buf, "qwen3moe.expert_count", 128);
        push_kv_u32(&mut buf, "qwen3moe.expert_used_count", 8);

        // Array of 4 f32 values should be skipped safely.
        push_str(&mut buf, "tokenizer.ggml.scores");
        buf.extend_from_slice(&9u32.to_le_bytes());
        buf.extend_from_slice(&6u32.to_le_bytes()); // f32
        buf.extend_from_slice(&4u64.to_le_bytes()); // count
        buf.extend_from_slice(&[0u8; 16]);

        let summary = read_gguf_summary_typed(&mut Cursor::new(buf)).unwrap();
        assert_eq!(summary.version, 3);
        assert_eq!(summary.tensor_count, 42);
        assert_eq!(summary.architecture.as_deref(), Some("qwen3moe"));
        assert_eq!(summary.block_count, Some(48));
        assert_eq!(summary.context_length, Some(131072));
        assert_eq!(summary.embedding_length, Some(2048));
        assert_eq!(summary.head_dim, Some(128)); // derived 2048 / 16
        assert_eq!(summary.expert_count, Some(128));
        assert_eq!(summary.expert_used_count, Some(8));
        assert_eq!(summary.file_type_id, Some(15));
        assert_eq!(summary.file_type.as_deref(), Some("Q4_K_M"));

        let j = summary.to_json();
        assert_eq!(j["head_dim"], 128);
        assert_eq!(j["file_type"], "Q4_K_M");
    }

    #[test]
    fn prefers_explicit_head_length_over_derived() {
        let mut buf = Vec::new();
        buf.extend_from_slice(GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&10u64.to_le_bytes());
        buf.extend_from_slice(&5u64.to_le_bytes());

        push_kv_str(&mut buf, "general.architecture", "qwen2");
        push_kv_u32(&mut buf, "general.file_type", 7); // Q8_0
        push_kv_u32(&mut buf, "qwen2.embedding_length", 896);
        push_kv_u32(&mut buf, "qwen2.attention.head_count", 14);
        push_kv_u32(&mut buf, "qwen2.attention.head_length", 128);

        let summary = read_gguf_summary_typed(&mut Cursor::new(buf)).unwrap();
        assert_eq!(summary.head_dim, Some(128));
        assert_eq!(summary.file_type.as_deref(), Some("Q8_0"));
    }

    #[test]
    fn rejects_bad_magic_invalid_or_negative_version_and_malicious_counts() {
        assert_eq!(
            read_gguf_summary_typed(&mut Cursor::new(b"NOPE\x03\0\0\0")).unwrap_err(),
            GgufError::InvalidMagic
        );

        for bad_v in [0u32, 1u32, 4u32, (-1i32) as u32, (-3i32) as u32] {
            let mut bad_ver = Vec::new();
            bad_ver.extend_from_slice(GGUF_MAGIC);
            bad_ver.extend_from_slice(&bad_v.to_le_bytes());
            bad_ver.extend_from_slice(&0u64.to_le_bytes());
            bad_ver.extend_from_slice(&0u64.to_le_bytes());
            assert_eq!(
                read_gguf_summary_typed(&mut Cursor::new(bad_ver)).unwrap_err(),
                GgufError::UnsupportedVersion(bad_v)
            );
        }

        let mut huge_tensors = Vec::new();
        huge_tensors.extend_from_slice(GGUF_MAGIC);
        huge_tensors.extend_from_slice(&3u32.to_le_bytes());
        huge_tensors.extend_from_slice(&(MAX_TENSORS + 1).to_le_bytes());
        huge_tensors.extend_from_slice(&0u64.to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(huge_tensors)).unwrap_err(),
            GgufError::OversizedHeader {
                field: "tensor_count",
                ..
            }
        ));

        let mut huge_kv = Vec::new();
        huge_kv.extend_from_slice(GGUF_MAGIC);
        huge_kv.extend_from_slice(&3u32.to_le_bytes());
        huge_kv.extend_from_slice(&1u64.to_le_bytes());
        huge_kv.extend_from_slice(&(MAX_KV_ENTRIES + 1).to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(huge_kv)).unwrap_err(),
            GgufError::OversizedHeader {
                field: "kv_count",
                ..
            }
        ));

        let mut huge_str = Vec::new();
        huge_str.extend_from_slice(GGUF_MAGIC);
        huge_str.extend_from_slice(&3u32.to_le_bytes());
        huge_str.extend_from_slice(&0u64.to_le_bytes());
        huge_str.extend_from_slice(&1u64.to_le_bytes());
        huge_str.extend_from_slice(&(MAX_STRING_BYTES + 1).to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(huge_str)).unwrap_err(),
            GgufError::OversizedHeader {
                field: "string_bytes",
                ..
            }
        ));

        let mut huge_arr = Vec::new();
        huge_arr.extend_from_slice(GGUF_MAGIC);
        huge_arr.extend_from_slice(&3u32.to_le_bytes());
        huge_arr.extend_from_slice(&0u64.to_le_bytes());
        huge_arr.extend_from_slice(&1u64.to_le_bytes());
        push_str(&mut huge_arr, "bad.array");
        huge_arr.extend_from_slice(&9u32.to_le_bytes()); // array
        huge_arr.extend_from_slice(&4u32.to_le_bytes()); // u32
        huge_arr.extend_from_slice(&(MAX_ARRAY_LEN + 1).to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(huge_arr)).unwrap_err(),
            GgufError::OversizedHeader {
                field: "array_len",
                ..
            }
        ));
    }

    #[test]
    fn rejects_truncated_nested_overflow_and_negative_file_type() {
        // Truncated skipped array on final KV entry.
        let mut trunc_arr = Vec::new();
        trunc_arr.extend_from_slice(GGUF_MAGIC);
        trunc_arr.extend_from_slice(&3u32.to_le_bytes());
        trunc_arr.extend_from_slice(&0u64.to_le_bytes());
        trunc_arr.extend_from_slice(&1u64.to_le_bytes());
        push_str(&mut trunc_arr, "tokenizer.ggml.scores");
        trunc_arr.extend_from_slice(&9u32.to_le_bytes()); // array
        trunc_arr.extend_from_slice(&6u32.to_le_bytes()); // f32
        trunc_arr.extend_from_slice(&10u64.to_le_bytes()); // 40 bytes needed
        trunc_arr.extend_from_slice(&[0u8; 8]); // only 8 bytes present
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(trunc_arr)).unwrap_err(),
            GgufError::Truncated(_)
        ));

        // Nested arrays exceeding MAX_NESTED_DEPTH.
        let mut deep_arr = Vec::new();
        deep_arr.extend_from_slice(GGUF_MAGIC);
        deep_arr.extend_from_slice(&3u32.to_le_bytes());
        deep_arr.extend_from_slice(&0u64.to_le_bytes());
        deep_arr.extend_from_slice(&1u64.to_le_bytes());
        push_str(&mut deep_arr, "nested");
        deep_arr.extend_from_slice(&9u32.to_le_bytes()); // outer vtype = array
        for _ in 0..=MAX_NESTED_DEPTH {
            deep_arr.extend_from_slice(&9u32.to_le_bytes()); // elem_type = array
            deep_arr.extend_from_slice(&1u64.to_le_bytes()); // count = 1
        }
        deep_arr.extend_from_slice(&4u32.to_le_bytes());
        deep_arr.extend_from_slice(&1u64.to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(deep_arr)).unwrap_err(),
            GgufError::NestingLimitExceeded(_)
        ));

        // Negative general.file_type.
        let mut neg_ft = Vec::new();
        neg_ft.extend_from_slice(GGUF_MAGIC);
        neg_ft.extend_from_slice(&3u32.to_le_bytes());
        neg_ft.extend_from_slice(&0u64.to_le_bytes());
        neg_ft.extend_from_slice(&1u64.to_le_bytes());
        push_str(&mut neg_ft, "general.file_type");
        neg_ft.extend_from_slice(&5u32.to_le_bytes()); // i32
        neg_ft.extend_from_slice(&(-1i32).to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(neg_ft)).unwrap_err(),
            GgufError::MalformedHeader(_)
        ));

        // Empty metadata key.
        let mut empty_key = Vec::new();
        empty_key.extend_from_slice(GGUF_MAGIC);
        empty_key.extend_from_slice(&3u32.to_le_bytes());
        empty_key.extend_from_slice(&0u64.to_le_bytes());
        empty_key.extend_from_slice(&1u64.to_le_bytes());
        push_str(&mut empty_key, "");
        empty_key.extend_from_slice(&4u32.to_le_bytes());
        empty_key.extend_from_slice(&1u32.to_le_bytes());
        assert!(matches!(
            read_gguf_summary_typed(&mut Cursor::new(empty_key)).unwrap_err(),
            GgufError::MalformedHeader(_)
        ));
    }
}
