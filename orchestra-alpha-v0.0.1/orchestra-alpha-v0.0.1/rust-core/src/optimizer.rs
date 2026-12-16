//! Persistent hardware-scoped benchmark evidence store and advisory config optimizer.
//! Never mixes results across different hardware identities and never silently mutates
//! committed configuration files.
#![allow(dead_code)]

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct BenchmarkRecord {
    pub hardware_key: String,
    pub environment_label: String,
    pub engine: String,
    pub model: String,
    pub quant: String,
    pub gpu_layers: u64,
    pub total_layers: u64,
    pub concurrency: u64,
    pub context_tokens: u64,
    pub kv_quant: String,
    pub vram_used_mib: u64,
    pub vram_total_mib: u64,
    pub ram_used_mib: u64,
    pub aggregate_tok_s: f64,
    pub per_agent_tok_s: f64,
    pub gpu_temp_c: u64,
    pub gpu_power_w: f64,
    pub status: String,
}

fn open_db(db_path: &Path) -> crate::Result<Connection> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let db = Connection::open(db_path)?;
    db.execute_batch(
        "create table if not exists benchmark_runs (
            id integer primary key autoincrement,
            recorded_at integer not null,
            hardware_key text not null,
            environment_label text not null,
            engine text not null,
            model text not null,
            quant text not null,
            gpu_layers integer not null,
            total_layers integer not null,
            concurrency integer not null,
            context_tokens integer not null,
            kv_quant text not null,
            vram_used_mib integer not null,
            vram_total_mib integer not null,
            ram_used_mib integer not null,
            aggregate_tok_s real not null,
            per_agent_tok_s real not null,
            gpu_temp_c integer not null,
            gpu_power_w real not null,
            status text not null
        );
        create index if not exists idx_bench_hw on benchmark_runs (hardware_key, status);",
    )?;
    Ok(db)
}

pub fn hardware_key_from_live(live: &Value) -> String {
    let os = live["os"].as_str().unwrap_or("unknown");
    let gpu = live["native_nvml"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|g| g["name"].as_str())
        .unwrap_or("cpu-only");
    let vram = live["native_nvml"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|g| g["memory"]["total_mib"].as_u64())
        .unwrap_or(0);
    let ram = live["total"].as_u64().unwrap_or(0);
    format!("{os}|{gpu}|vram{vram}|ram{ram}")
}

pub fn record_run(db_path: &Path, rec: &BenchmarkRecord) -> crate::Result<()> {
    let db = open_db(db_path)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    db.execute(
        "insert into benchmark_runs (
            recorded_at, hardware_key, environment_label, engine, model, quant,
            gpu_layers, total_layers, concurrency, context_tokens, kv_quant,
            vram_used_mib, vram_total_mib, ram_used_mib, aggregate_tok_s,
            per_agent_tok_s, gpu_temp_c, gpu_power_w, status
        ) values (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        params![
            now,
            rec.hardware_key,
            rec.environment_label,
            rec.engine,
            rec.model,
            rec.quant,
            rec.gpu_layers as i64,
            rec.total_layers as i64,
            rec.concurrency as i64,
            rec.context_tokens as i64,
            rec.kv_quant,
            rec.vram_used_mib as i64,
            rec.vram_total_mib as i64,
            rec.ram_used_mib as i64,
            rec.aggregate_tok_s,
            rec.per_agent_tok_s,
            rec.gpu_temp_c as i64,
            rec.gpu_power_w,
            rec.status,
        ],
    )?;
    Ok(())
}

pub fn record_from_json(db_path: &Path, v: &Value) -> crate::Result<()> {
    let rec = BenchmarkRecord {
        hardware_key: v["hardware_key"]
            .as_str()
            .ok_or_else(|| crate::err("missing hardware_key"))?
            .to_string(),
        environment_label: v["environment_label"]
            .as_str()
            .unwrap_or("unspecified")
            .to_string(),
        engine: v["engine"].as_str().unwrap_or("llama.cpp").to_string(),
        model: v["model"].as_str().unwrap_or("unknown").to_string(),
        quant: v["quant"].as_str().unwrap_or("unknown").to_string(),
        gpu_layers: v["gpu_layers"].as_u64().unwrap_or(0),
        total_layers: v["total_layers"].as_u64().unwrap_or(0),
        concurrency: v["concurrency"].as_u64().unwrap_or(1),
        context_tokens: v["context_tokens"].as_u64().unwrap_or(4096),
        kv_quant: v["kv_quant"].as_str().unwrap_or("f16").to_string(),
        vram_used_mib: v["vram_used_mib"].as_u64().unwrap_or(0),
        vram_total_mib: v["vram_total_mib"].as_u64().unwrap_or(0),
        ram_used_mib: v["ram_used_mib"].as_u64().unwrap_or(0),
        aggregate_tok_s: v["aggregate_tok_s"].as_f64().unwrap_or(0.0),
        per_agent_tok_s: v["per_agent_tok_s"].as_f64().unwrap_or(0.0),
        gpu_temp_c: v["gpu_temp_c"].as_u64().unwrap_or(0),
        gpu_power_w: v["gpu_power_w"].as_f64().unwrap_or(0.0),
        status: v["status"].as_str().unwrap_or("PASS").to_string(),
    };
    record_run(db_path, &rec)
}

pub fn propose_advisory(
    db_path: &Path,
    hardware_key: &str,
    max_temp_c: u64,
    min_vram_headroom_mib: u64,
) -> crate::Result<Value> {
    let db = open_db(db_path)?;
    let mut stmt = db.prepare(
        "select environment_label, engine, model, quant, gpu_layers, total_layers,
                concurrency, context_tokens, kv_quant, vram_used_mib, vram_total_mib,
                aggregate_tok_s, per_agent_tok_s, gpu_temp_c, gpu_power_w
         from benchmark_runs
         where hardware_key = ?1
           and status = 'PASS'
           and gpu_temp_c < ?2
           and (vram_total_mib = 0 or (vram_total_mib - vram_used_mib) >= ?3)
         order by aggregate_tok_s desc, gpu_temp_c asc
         limit 5",
    )?;
    let rows = stmt
        .query_map(
            params![
                hardware_key,
                max_temp_c as i64,
                min_vram_headroom_mib as i64
            ],
            |r| {
                let vram_used: i64 = r.get(9)?;
                let vram_total: i64 = r.get(10)?;
                Ok(json!({
                    "environment_label": r.get::<_, String>(0)?,
                    "engine": r.get::<_, String>(1)?,
                    "model": r.get::<_, String>(2)?,
                    "quant": r.get::<_, String>(3)?,
                    "gpu_layers": r.get::<_, i64>(4)?,
                    "total_layers": r.get::<_, i64>(5)?,
                    "concurrency": r.get::<_, i64>(6)?,
                    "context_tokens": r.get::<_, i64>(7)?,
                    "kv_quant": r.get::<_, String>(8)?,
                    "vram_used_mib": vram_used,
                    "vram_free_mib": (vram_total - vram_used).max(0),
                    "aggregate_tok_s": r.get::<_, f64>(11)?,
                    "per_agent_tok_s": r.get::<_, f64>(12)?,
                    "gpu_temp_c": r.get::<_, i64>(13)?,
                    "gpu_power_w": r.get::<_, f64>(14)?
                }))
            },
        )?
        .collect::<std::result::Result<Vec<Value>, _>>()?;

    let total_for_hw: i64 = db.query_row(
        "select count(*) from benchmark_runs where hardware_key = ?1",
        params![hardware_key],
        |r| r.get(0),
    )?;

    if let Some(best) = rows.first() {
        Ok(json!({
            "advisory_only": true,
            "hardware_key": hardware_key,
            "total_recorded_runs_for_hardware": total_for_hw,
            "safe_candidates_count": rows.len(),
            "constraints": {
                "max_temp_c": max_temp_c,
                "min_vram_headroom_mib": min_vram_headroom_mib
            },
            "proposed": best,
            "top_candidates": rows
        }))
    } else {
        Ok(json!({
            "advisory_only": true,
            "hardware_key": hardware_key,
            "total_recorded_runs_for_hardware": total_for_hw,
            "safe_candidates_count": 0,
            "constraints": {
                "max_temp_c": max_temp_c,
                "min_vram_headroom_mib": min_vram_headroom_mib
            },
            "proposed": Value::Null,
            "reason": "No verified safe benchmark runs recorded for this hardware identity"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimizer_scopes_proposals_to_hardware_identity_and_filters_unsafe_runs() {
        let tmp = std::env::temp_dir().join(format!(
            "orchestra-opt-test-{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let t4_key = "linux|Tesla T4|vram15360|ram52214";
        let rtx5080_key = "linux|RTX 5080 Laptop|vram16384|ram32768";

        // Safe sweet-spot run (602 MiB headroom, 61C)
        record_run(
            &tmp,
            &BenchmarkRecord {
                hardware_key: t4_key.into(),
                environment_label: "Google Colab Tesla T4 High-RAM".into(),
                engine: "llama.cpp".into(),
                model: "Qwen3.5-35B-A3B".into(),
                quant: "Q4_K_M".into(),
                gpu_layers: 25,
                total_layers: 40,
                concurrency: 4,
                context_tokens: 16384,
                kv_quant: "q8_0".into(),
                vram_used_mib: 14311,
                vram_total_mib: 15360,
                ram_used_mib: 8192,
                aggregate_tok_s: 43.47,
                per_agent_tok_s: 10.87,
                gpu_temp_c: 61,
                gpu_power_w: 42.14,
                status: "PASS".into(),
            },
        )
        .unwrap();

        // Faster run, but violates 512 MiB VRAM headroom (only 54 MiB free)
        record_run(
            &tmp,
            &BenchmarkRecord {
                hardware_key: t4_key.into(),
                environment_label: "Google Colab Tesla T4 High-RAM".into(),
                engine: "llama.cpp".into(),
                model: "Qwen3.5-35B-A3B".into(),
                quant: "Q4_K_M".into(),
                gpu_layers: 26,
                total_layers: 40,
                concurrency: 6,
                context_tokens: 24576,
                kv_quant: "q4_0".into(),
                vram_used_mib: 15306,
                vram_total_mib: 15360,
                ram_used_mib: 7500,
                aggregate_tok_s: 52.78,
                per_agent_tok_s: 8.80,
                gpu_temp_c: 72,
                gpu_power_w: 43.03,
                status: "PASS".into(),
            },
        )
        .unwrap();

        // T4 proposal with 512 MiB headroom selects 25-layer safe sweet spot
        let t4_prop = propose_advisory(&tmp, t4_key, 85, 512).unwrap();
        assert_eq!(t4_prop["advisory_only"], true);
        assert_eq!(t4_prop["proposed"]["gpu_layers"], 25);
        assert_eq!(t4_prop["proposed"]["aggregate_tok_s"], 43.47);

        // RTX 5080 must NOT receive T4 benchmark proposals
        let rtx_prop = propose_advisory(&tmp, rtx5080_key, 85, 512).unwrap();
        assert!(rtx_prop["proposed"].is_null());

        let _ = std::fs::remove_file(&tmp);
    }
}
