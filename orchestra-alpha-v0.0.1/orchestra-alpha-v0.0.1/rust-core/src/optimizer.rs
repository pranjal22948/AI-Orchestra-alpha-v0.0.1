//! Hardened persistent hardware-scoped benchmark evidence store and advisory optimizer.
//! Enforces strict evidence provenance, rejects incomplete/unsafe records, distinguishes
//! peak vs end-of-test memory, and ranks with multi-factor quality + safety criteria.
#![allow(dead_code)]

use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VALID_EVIDENCE_CLASSES: &[&str] = &[
    "synthetic",
    "mock",
    "physical-measured",
    "operator-attested",
];

#[derive(Clone, Debug)]
pub struct BenchmarkRecord {
    pub hardware_key: String,
    pub environment_label: String,
    pub evidence_class: String,
    pub provenance: String,
    pub cpu_model: String,
    pub gpu_arch: String,
    pub gpu_name: String,
    pub ram_total_mib: u64,
    pub vram_total_mib: u64,
    pub mem_bandwidth_gb_s: Option<f64>,
    pub gpu_power_limit_w: Option<f64>,
    pub driver_version: String,
    pub engine: String,
    pub engine_version: String,
    pub model: String,
    pub model_sha256: String,
    pub quant: String,
    pub prompt_suite: String,
    pub gpu_layers: u64,
    pub total_layers: u64,
    pub concurrency: u64,
    pub context_tokens: u64,
    pub kv_quant: String,
    pub peak_vram_mib: u64,
    pub end_vram_mib: u64,
    pub peak_ram_mib: u64,
    pub end_ram_mib: u64,
    pub aggregate_tok_s: f64,
    pub per_agent_tok_s: f64,
    pub p95_latency_ms: f64,
    pub completed_answer_rate: f64,
    pub task_accuracy: Option<f64>,
    pub stability_score: f64,
    pub gpu_temp_c: Option<u64>,
    pub gpu_power_w: Option<f64>,
    pub status: String,
}

fn valid_unit_interval(v: f64) -> bool {
    v.is_finite() && (0.0..=1.0).contains(&v)
}

pub fn validate_record(rec: &BenchmarkRecord) -> crate::Result<()> {
    if rec.hardware_key.trim().is_empty() {
        return Err(crate::err("missing hardware_key"));
    }
    if !VALID_EVIDENCE_CLASSES.contains(&rec.evidence_class.as_str()) {
        return Err(crate::err(
            "invalid or missing evidence_class (expected synthetic|mock|physical-measured|operator-attested)",
        ));
    }
    if rec.provenance.trim().is_empty() {
        return Err(crate::err("missing measurement provenance"));
    }
    if rec.status != "PASS" {
        return Err(crate::err(
            "only status='PASS' benchmark runs may be admitted",
        ));
    }
    if rec.ram_total_mib == 0 || rec.concurrency == 0 || rec.context_tokens == 0 {
        return Err(crate::err(
            "ram_total_mib, concurrency, and context_tokens must be > 0",
        ));
    }
    if rec.total_layers > 0 && rec.gpu_layers > rec.total_layers {
        return Err(crate::err("gpu_layers cannot exceed total_layers"));
    }
    if rec.peak_vram_mib < rec.end_vram_mib {
        return Err(crate::err("peak_vram_mib cannot be less than end_vram_mib"));
    }
    if rec.peak_ram_mib < rec.end_ram_mib {
        return Err(crate::err("peak_ram_mib cannot be less than end_ram_mib"));
    }
    if rec.vram_total_mib > 0 {
        if rec.peak_vram_mib > rec.vram_total_mib {
            return Err(crate::err("peak_vram_mib exceeds vram_total_mib"));
        }
        match rec.gpu_temp_c {
            Some(t) if (1..=120).contains(&t) => {}
            _ => {
                return Err(crate::err(
                    "GPU benchmark requires valid measured gpu_temp_c (1..=120)",
                ));
            }
        }
    }
    if !rec.aggregate_tok_s.is_finite() || rec.aggregate_tok_s <= 0.0 {
        return Err(crate::err("aggregate_tok_s must be finite and > 0"));
    }
    if !rec.per_agent_tok_s.is_finite() || rec.per_agent_tok_s <= 0.0 {
        return Err(crate::err("per_agent_tok_s must be finite and > 0"));
    }
    if !rec.p95_latency_ms.is_finite() || rec.p95_latency_ms <= 0.0 {
        return Err(crate::err("p95_latency_ms must be finite and > 0"));
    }
    if !valid_unit_interval(rec.completed_answer_rate) {
        return Err(crate::err("completed_answer_rate must be within 0.0..=1.0"));
    }
    if !valid_unit_interval(rec.stability_score) {
        return Err(crate::err("stability_score must be within 0.0..=1.0"));
    }
    if let Some(acc) = rec.task_accuracy {
        if !valid_unit_interval(acc) {
            return Err(crate::err("task_accuracy must be within 0.0..=1.0"));
        }
    }
    if let Some(bw) = rec.mem_bandwidth_gb_s {
        if !bw.is_finite() || bw <= 0.0 {
            return Err(crate::err("mem_bandwidth_gb_s must be finite and > 0"));
        }
    }
    if let Some(p) = rec.gpu_power_w {
        if !p.is_finite() || p < 0.0 {
            return Err(crate::err("gpu_power_w must be finite and >= 0"));
        }
    }
    Ok(())
}

fn open_db(db_path: &Path) -> crate::Result<Connection> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let db = Connection::open(db_path)?;
    db.execute_batch(
        "create table if not exists benchmark_evidence (
            id integer primary key autoincrement,
            recorded_at integer not null,
            hardware_key text not null,
            environment_label text not null,
            evidence_class text not null,
            provenance text not null,
            cpu_model text not null,
            gpu_arch text not null,
            gpu_name text not null,
            ram_total_mib integer not null,
            vram_total_mib integer not null,
            mem_bandwidth_gb_s real,
            gpu_power_limit_w real,
            driver_version text not null,
            engine text not null,
            engine_version text not null,
            model text not null,
            model_sha256 text not null,
            quant text not null,
            prompt_suite text not null,
            gpu_layers integer not null,
            total_layers integer not null,
            concurrency integer not null,
            context_tokens integer not null,
            kv_quant text not null,
            peak_vram_mib integer not null,
            end_vram_mib integer not null,
            peak_ram_mib integer not null,
            end_ram_mib integer not null,
            aggregate_tok_s real not null,
            per_agent_tok_s real not null,
            p95_latency_ms real not null,
            completed_answer_rate real not null,
            task_accuracy real,
            stability_score real not null,
            gpu_temp_c integer,
            gpu_power_w real,
            status text not null
        );
        create index if not exists idx_bench_ev_hw on benchmark_evidence (hardware_key, evidence_class, status);",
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
    validate_record(rec)?;
    let db = open_db(db_path)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    db.execute(
        "insert into benchmark_evidence (
            recorded_at, hardware_key, environment_label, evidence_class, provenance,
            cpu_model, gpu_arch, gpu_name, ram_total_mib, vram_total_mib,
            mem_bandwidth_gb_s, gpu_power_limit_w, driver_version, engine, engine_version,
            model, model_sha256, quant, prompt_suite, gpu_layers, total_layers,
            concurrency, context_tokens, kv_quant, peak_vram_mib, end_vram_mib,
            peak_ram_mib, end_ram_mib, aggregate_tok_s, per_agent_tok_s, p95_latency_ms,
            completed_answer_rate, task_accuracy, stability_score, gpu_temp_c, gpu_power_w, status
        ) values (
            ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,
            ?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37
        )",
        params![
            now,
            rec.hardware_key,
            rec.environment_label,
            rec.evidence_class,
            rec.provenance,
            rec.cpu_model,
            rec.gpu_arch,
            rec.gpu_name,
            rec.ram_total_mib as i64,
            rec.vram_total_mib as i64,
            rec.mem_bandwidth_gb_s,
            rec.gpu_power_limit_w,
            rec.driver_version,
            rec.engine,
            rec.engine_version,
            rec.model,
            rec.model_sha256,
            rec.quant,
            rec.prompt_suite,
            rec.gpu_layers as i64,
            rec.total_layers as i64,
            rec.concurrency as i64,
            rec.context_tokens as i64,
            rec.kv_quant,
            rec.peak_vram_mib as i64,
            rec.end_vram_mib as i64,
            rec.peak_ram_mib as i64,
            rec.end_ram_mib as i64,
            rec.aggregate_tok_s,
            rec.per_agent_tok_s,
            rec.p95_latency_ms,
            rec.completed_answer_rate,
            rec.task_accuracy,
            rec.stability_score,
            rec.gpu_temp_c.map(|t| t as i64),
            rec.gpu_power_w,
            rec.status,
        ],
    )?;
    Ok(())
}

fn req_str(v: &Value, k: &str) -> crate::Result<String> {
    v[k].as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| crate::err(&format!("missing required string field: {k}")))
}

fn req_u64(v: &Value, k: &str) -> crate::Result<u64> {
    v[k].as_u64()
        .ok_or_else(|| crate::err(&format!("missing required integer field: {k}")))
}

fn req_f64(v: &Value, k: &str) -> crate::Result<f64> {
    v[k].as_f64()
        .ok_or_else(|| crate::err(&format!("missing required numeric field: {k}")))
}

pub fn record_from_json(db_path: &Path, v: &Value) -> crate::Result<()> {
    let rec = BenchmarkRecord {
        hardware_key: req_str(v, "hardware_key")?,
        environment_label: req_str(v, "environment_label")?,
        evidence_class: req_str(v, "evidence_class")?,
        provenance: req_str(v, "provenance")?,
        cpu_model: v["cpu_model"].as_str().unwrap_or("unknown").to_string(),
        gpu_arch: v["gpu_arch"].as_str().unwrap_or("unknown").to_string(),
        gpu_name: v["gpu_name"].as_str().unwrap_or("cpu-only").to_string(),
        ram_total_mib: req_u64(v, "ram_total_mib")?,
        vram_total_mib: req_u64(v, "vram_total_mib")?,
        mem_bandwidth_gb_s: v["mem_bandwidth_gb_s"].as_f64(),
        gpu_power_limit_w: v["gpu_power_limit_w"].as_f64(),
        driver_version: v["driver_version"]
            .as_str()
            .unwrap_or("unknown")
            .to_string(),
        engine: req_str(v, "engine")?,
        engine_version: v["engine_version"]
            .as_str()
            .unwrap_or("unknown")
            .to_string(),
        model: req_str(v, "model")?,
        model_sha256: v["model_sha256"].as_str().unwrap_or("unknown").to_string(),
        quant: req_str(v, "quant")?,
        prompt_suite: v["prompt_suite"]
            .as_str()
            .unwrap_or("unspecified")
            .to_string(),
        gpu_layers: req_u64(v, "gpu_layers")?,
        total_layers: req_u64(v, "total_layers")?,
        concurrency: req_u64(v, "concurrency")?,
        context_tokens: req_u64(v, "context_tokens")?,
        kv_quant: req_str(v, "kv_quant")?,
        peak_vram_mib: req_u64(v, "peak_vram_mib")?,
        end_vram_mib: req_u64(v, "end_vram_mib")?,
        peak_ram_mib: req_u64(v, "peak_ram_mib")?,
        end_ram_mib: req_u64(v, "end_ram_mib")?,
        aggregate_tok_s: req_f64(v, "aggregate_tok_s")?,
        per_agent_tok_s: req_f64(v, "per_agent_tok_s")?,
        p95_latency_ms: req_f64(v, "p95_latency_ms")?,
        completed_answer_rate: req_f64(v, "completed_answer_rate")?,
        task_accuracy: v["task_accuracy"].as_f64(),
        stability_score: req_f64(v, "stability_score")?,
        gpu_temp_c: v["gpu_temp_c"].as_u64(),
        gpu_power_w: v["gpu_power_w"].as_f64(),
        status: req_str(v, "status")?,
    };
    record_run(db_path, &rec)
}

fn composite_score(
    aggregate_tok_s: f64,
    per_agent_tok_s: f64,
    p95_latency_ms: f64,
    completed_answer_rate: f64,
    task_accuracy: Option<f64>,
    stability_score: f64,
    vram_headroom_ratio: f64,
) -> f64 {
    let acc = task_accuracy.unwrap_or(completed_answer_rate);
    let latency_factor = (5000.0 / p95_latency_ms.max(100.0)).min(1.5);
    let throughput_factor =
        (aggregate_tok_s / 50.0).min(1.5) * 0.25 + (per_agent_tok_s / 20.0).min(1.5) * 0.15;
    let quality_factor = completed_answer_rate * 0.25 + acc * 0.15 + stability_score * 0.10;
    let headroom_factor = vram_headroom_ratio.clamp(0.0, 0.25) * 0.40;
    ((quality_factor + throughput_factor + headroom_factor + latency_factor * 0.05) * 1000.0)
        .round()
        / 1000.0
}

pub fn propose_advisory(
    db_path: &Path,
    hardware_key: &str,
    max_temp_c: u64,
    min_vram_headroom_mib: u64,
) -> crate::Result<Value> {
    let db = open_db(db_path)?;
    let mut stmt = db.prepare(
        "select recorded_at, environment_label, evidence_class, provenance, engine, engine_version,
                model, model_sha256, quant, prompt_suite, gpu_layers, total_layers, concurrency,
                context_tokens, kv_quant, peak_vram_mib, end_vram_mib, vram_total_mib,
                peak_ram_mib, end_ram_mib, aggregate_tok_s, per_agent_tok_s, p95_latency_ms,
                completed_answer_rate, task_accuracy, stability_score, gpu_temp_c, gpu_power_w
         from benchmark_evidence
         where hardware_key = ?1
           and status = 'PASS'
           and evidence_class in ('physical-measured', 'operator-attested')
           and completed_answer_rate >= 0.80
           and (vram_total_mib = 0 or (gpu_temp_c is not null and gpu_temp_c < ?2 and (vram_total_mib - peak_vram_mib) >= ?3))",
    )?;
    let mut scored: Vec<(f64, Value)> = Vec::new();
    let rows = stmt.query_map(
        params![
            hardware_key,
            max_temp_c as i64,
            min_vram_headroom_mib as i64
        ],
        |r| {
            let peak_vram: i64 = r.get(15)?;
            let end_vram: i64 = r.get(16)?;
            let vram_total: i64 = r.get(17)?;
            let agg: f64 = r.get(20)?;
            let per_ag: f64 = r.get(21)?;
            let p95: f64 = r.get(22)?;
            let ans_rate: f64 = r.get(23)?;
            let acc: Option<f64> = r.get(24)?;
            let stab: f64 = r.get(25)?;
            let free_vram = (vram_total - peak_vram).max(0);
            let headroom_ratio = if vram_total > 0 {
                free_vram as f64 / vram_total as f64
            } else {
                0.15
            };
            let score = composite_score(agg, per_ag, p95, ans_rate, acc, stab, headroom_ratio);
            Ok((
                score,
                json!({
                    "composite_score": score,
                    "recorded_at": r.get::<_, i64>(0)?,
                    "environment_label": r.get::<_, String>(1)?,
                    "evidence_class": r.get::<_, String>(2)?,
                    "provenance": r.get::<_, String>(3)?,
                    "engine": r.get::<_, String>(4)?,
                    "engine_version": r.get::<_, String>(5)?,
                    "model": r.get::<_, String>(6)?,
                    "model_sha256": r.get::<_, String>(7)?,
                    "quant": r.get::<_, String>(8)?,
                    "prompt_suite": r.get::<_, String>(9)?,
                    "gpu_layers": r.get::<_, i64>(10)?,
                    "total_layers": r.get::<_, i64>(11)?,
                    "concurrency": r.get::<_, i64>(12)?,
                    "context_tokens": r.get::<_, i64>(13)?,
                    "kv_quant": r.get::<_, String>(14)?,
                    "peak_vram_mib": peak_vram,
                    "end_vram_mib": end_vram,
                    "peak_vram_free_mib": free_vram,
                    "peak_ram_mib": r.get::<_, i64>(18)?,
                    "end_ram_mib": r.get::<_, i64>(19)?,
                    "aggregate_tok_s": agg,
                    "per_agent_tok_s": per_ag,
                    "p95_latency_ms": p95,
                    "completed_answer_rate": ans_rate,
                    "task_accuracy": acc,
                    "stability_score": stab,
                    "gpu_temp_c": r.get::<_, Option<i64>>(26)?,
                    "gpu_power_w": r.get::<_, Option<f64>>(27)?
                }),
            ))
        },
    )?;
    for row in rows {
        scored.push(row?);
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top: Vec<Value> = scored.into_iter().take(5).map(|(_, v)| v).collect();

    let total_for_hw: i64 = db.query_row(
        "select count(*) from benchmark_evidence where hardware_key = ?1",
        params![hardware_key],
        |r| r.get(0),
    )?;

    if let Some(best) = top.first() {
        Ok(json!({
            "advisory_only": true,
            "hardware_key": hardware_key,
            "total_recorded_runs_for_hardware": total_for_hw,
            "safe_candidates_count": top.len(),
            "ranking_policy": "multi-factor (completed_answer_rate, task_accuracy, stability, peak VRAM headroom, throughput, latency)",
            "constraints": {
                "max_temp_c": max_temp_c,
                "min_vram_headroom_mib": min_vram_headroom_mib,
                "min_completed_answer_rate": 0.80,
                "allowed_evidence_classes": ["physical-measured", "operator-attested"]
            },
            "proposed": best,
            "top_candidates": top
        }))
    } else {
        Ok(json!({
            "advisory_only": true,
            "hardware_key": hardware_key,
            "total_recorded_runs_for_hardware": total_for_hw,
            "safe_candidates_count": 0,
            "constraints": {
                "max_temp_c": max_temp_c,
                "min_vram_headroom_mib": min_vram_headroom_mib,
                "min_completed_answer_rate": 0.80,
                "allowed_evidence_classes": ["physical-measured", "operator-attested"]
            },
            "proposed": Value::Null,
            "reason": "No verified physical/operator-attested safe benchmark runs recorded for this hardware identity"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_t4_record(
        gpu_layers: u64,
        peak_vram: u64,
        agg: f64,
        ans_rate: f64,
        evidence_class: &str,
    ) -> BenchmarkRecord {
        BenchmarkRecord {
            hardware_key: "linux|Tesla T4|vram15360|ram52214".into(),
            environment_label: "Google Colab Tesla T4 High-RAM".into(),
            evidence_class: evidence_class.into(),
            provenance: "colab-vram-sweetspot-report.json".into(),
            cpu_model: "Intel Xeon 2.00GHz".into(),
            gpu_arch: "sm_75".into(),
            gpu_name: "Tesla T4".into(),
            ram_total_mib: 52214,
            vram_total_mib: 15360,
            mem_bandwidth_gb_s: Some(320.0),
            gpu_power_limit_w: Some(70.0),
            driver_version: "580.82.07".into(),
            engine: "llama.cpp".into(),
            engine_version: "ggml-cuda-sm75".into(),
            model: "Qwen3.5-35B-A3B".into(),
            model_sha256: "3b46d1066bc91cc2d613e3bc22ce691dd77e6f0d33c9060690d24ce6de494375".into(),
            quant: "Q4_K_M".into(),
            prompt_suite: "multi-agent-4to8".into(),
            gpu_layers,
            total_layers: 40,
            concurrency: 4,
            context_tokens: 16384,
            kv_quant: "q8_0".into(),
            peak_vram_mib: peak_vram,
            end_vram_mib: peak_vram.saturating_sub(50),
            peak_ram_mib: 9200,
            end_ram_mib: 8800,
            aggregate_tok_s: agg,
            per_agent_tok_s: agg / 4.0,
            p95_latency_ms: 12000.0,
            completed_answer_rate: ans_rate,
            task_accuracy: Some(ans_rate),
            stability_score: 0.98,
            gpu_temp_c: Some(61),
            gpu_power_w: Some(42.14),
            status: "PASS".into(),
        }
    }

    #[test]
    fn optimizer_rejects_malformed_incomplete_and_unsafe_evidence() {
        let mut missing_temp = sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured");
        missing_temp.gpu_temp_c = None;
        assert!(validate_record(&missing_temp).is_err());

        let mut bad_class = sample_t4_record(25, 14311, 43.47, 1.0, "guessed");
        assert!(validate_record(&bad_class).is_err());
        bad_class.evidence_class = "physical-measured".into();
        bad_class.peak_vram_mib = 1000;
        bad_class.end_vram_mib = 2000;
        assert!(validate_record(&bad_class).is_err());

        let mut failed_status = sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured");
        failed_status.status = "OOM".into();
        assert!(validate_record(&failed_status).is_err());

        let mut nan_tok = sample_t4_record(25, 14311, f64::NAN, 1.0, "physical-measured");
        assert!(validate_record(&nan_tok).is_err());
        nan_tok.aggregate_tok_s = 40.0;
        nan_tok.per_agent_tok_s = 10.0;
        assert!(validate_record(&nan_tok).is_ok());
    }

    #[test]
    fn optimizer_scopes_to_hardware_excludes_synthetic_and_uses_multifactor_ranking() {
        let tmp = std::env::temp_dir().join(format!(
            "orchestra-opt-v3-{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let t4_key = "linux|Tesla T4|vram15360|ram52214";
        let rtx5080_key = "linux|RTX 5080 Laptop|vram16384|ram32768";

        // Synthetic run must NOT be proposed for physical tuning
        record_run(&tmp, &sample_t4_record(25, 13000, 99.0, 1.0, "synthetic")).unwrap();
        // Fast run with broken completed_answer_rate (0.40) must NOT be proposed
        record_run(
            &tmp,
            &sample_t4_record(25, 14311, 60.0, 0.40, "physical-measured"),
        )
        .unwrap();
        // Safe, high-quality 25-layer run
        record_run(
            &tmp,
            &sample_t4_record(25, 14311, 43.47, 0.98, "physical-measured"),
        )
        .unwrap();
        // Tight headroom 26-layer run (only 54 MiB free < 512 MiB guard)
        record_run(
            &tmp,
            &sample_t4_record(26, 15306, 52.78, 1.0, "physical-measured"),
        )
        .unwrap();

        let t4_prop = propose_advisory(&tmp, t4_key, 85, 512).unwrap();
        assert_eq!(t4_prop["advisory_only"], true);
        assert_eq!(t4_prop["proposed"]["gpu_layers"], 25);
        assert_eq!(t4_prop["proposed"]["evidence_class"], "physical-measured");
        assert_eq!(t4_prop["proposed"]["aggregate_tok_s"], 43.47);

        let rtx_prop = propose_advisory(&tmp, rtx5080_key, 85, 512).unwrap();
        assert!(rtx_prop["proposed"].is_null());

        let _ = std::fs::remove_file(&tmp);
    }
}
