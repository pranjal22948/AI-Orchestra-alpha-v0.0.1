//! Hardened persistent hardware-scoped benchmark evidence store and advisory optimizer.
//! Enforces strict evidence provenance, validates full hardware/workload identity,
//! separates completed-answer rate from measured accuracy, separates physical-measured
//! and operator-attested provenance, and never mixes incompatible prompt suites.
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
    pub model_format: String,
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

fn is_placeholder(s: &str) -> bool {
    let t = s.trim().to_lowercase();
    t.is_empty() || matches!(t.as_str(), "unknown" | "unspecified" | "none" | "n/a")
}

fn is_valid_sha256(s: &str) -> bool {
    let t = s.trim();
    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())
}

fn to_i64(v: u64, field: &str) -> crate::Result<i64> {
    i64::try_from(v).map_err(|_| crate::err(&format!("integer overflow converting {field} to i64")))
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
    if rec.peak_ram_mib > rec.ram_total_mib {
        return Err(crate::err("peak_ram_mib exceeds ram_total_mib"));
    }
    // Validate SQLite i64 bounds explicitly
    let _ = to_i64(rec.ram_total_mib, "ram_total_mib")?;
    let _ = to_i64(rec.vram_total_mib, "vram_total_mib")?;
    let _ = to_i64(rec.peak_vram_mib, "peak_vram_mib")?;
    let _ = to_i64(rec.peak_ram_mib, "peak_ram_mib")?;

    let strict_measured = matches!(
        rec.evidence_class.as_str(),
        "physical-measured" | "operator-attested"
    );
    if strict_measured {
        if !is_valid_sha256(&rec.model_sha256) {
            return Err(crate::err(
                "measured benchmark requires valid 64-hex model_sha256",
            ));
        }
        if is_placeholder(&rec.engine_version) {
            return Err(crate::err(
                "measured benchmark requires non-placeholder engine_version",
            ));
        }
        if is_placeholder(&rec.model_format) {
            return Err(crate::err(
                "measured benchmark requires non-placeholder model_format",
            ));
        }
        if is_placeholder(&rec.quant) || is_placeholder(&rec.kv_quant) {
            return Err(crate::err(
                "measured benchmark requires explicit quant and kv_quant",
            ));
        }
        if is_placeholder(&rec.prompt_suite) {
            return Err(crate::err(
                "measured benchmark requires explicit prompt_suite",
            ));
        }
        if is_placeholder(&rec.cpu_model) {
            return Err(crate::err("measured benchmark requires explicit cpu_model"));
        }
    }
    if rec.vram_total_mib == 0 && rec.peak_vram_mib > 0 {
        return Err(crate::err(
            "peak_vram_mib must be 0 when vram_total_mib is 0",
        ));
    }
    if let Some(pl) = rec.gpu_power_limit_w {
        if !pl.is_finite() || pl <= 0.0 {
            return Err(crate::err("gpu_power_limit_w must be finite and > 0"));
        }
    }
    if rec.vram_total_mib > 0 {
        if rec.peak_vram_mib > rec.vram_total_mib {
            return Err(crate::err("peak_vram_mib exceeds vram_total_mib"));
        }
        if strict_measured && (is_placeholder(&rec.driver_version) || is_placeholder(&rec.gpu_arch))
        {
            return Err(crate::err(
                "GPU measured benchmark requires explicit driver_version and gpu_arch",
            ));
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
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch(
        "pragma journal_mode=WAL;
         create table if not exists benchmark_evidence_v2 (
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
            model_format text not null,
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
        create index if not exists idx_bench_ev2_hw on benchmark_evidence_v2 (hardware_key, prompt_suite, evidence_class, status);
        create table if not exists tuning_decisions (
            id integer primary key autoincrement,
            decided_at integer not null,
            hardware_key text not null,
            objective_profile text not null,
            action text not null,
            candidate_model text,
            candidate_concurrency integer,
            candidate_kv_quant text,
            composite_score real,
            reasons text not null
        );",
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
    let arch = crate::engine::probe_gpu_compute_cap().unwrap_or_else(|| "noarch".to_string());
    let vram = live["native_nvml"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|g| g["memory"]["total_mib"].as_u64())
        .unwrap_or(0);
    let ram = live["total"].as_u64().unwrap_or(0);
    let threads = live["threads"].as_u64().unwrap_or(0);
    format!("{os}|{gpu}|arch{arch}|vram{vram}|ram{ram}|cpu{threads}")
}

pub fn record_run(db_path: &Path, rec: &BenchmarkRecord) -> crate::Result<()> {
    validate_record(rec)?;
    let db = open_db(db_path)?;
    let now = to_i64(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        "recorded_at",
    )?;
    db.execute(
        "insert into benchmark_evidence_v2 (
            recorded_at, hardware_key, environment_label, evidence_class, provenance,
            cpu_model, gpu_arch, gpu_name, ram_total_mib, vram_total_mib,
            mem_bandwidth_gb_s, gpu_power_limit_w, driver_version, engine, engine_version,
            model, model_format, model_sha256, quant, prompt_suite, gpu_layers, total_layers,
            concurrency, context_tokens, kv_quant, peak_vram_mib, end_vram_mib,
            peak_ram_mib, end_ram_mib, aggregate_tok_s, per_agent_tok_s, p95_latency_ms,
            completed_answer_rate, task_accuracy, stability_score, gpu_temp_c, gpu_power_w, status
        ) values (
            ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,
            ?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,?36,?37,?38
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
            to_i64(rec.ram_total_mib, "ram_total_mib")?,
            to_i64(rec.vram_total_mib, "vram_total_mib")?,
            rec.mem_bandwidth_gb_s,
            rec.gpu_power_limit_w,
            rec.driver_version,
            rec.engine,
            rec.engine_version,
            rec.model,
            rec.model_format,
            rec.model_sha256,
            rec.quant,
            rec.prompt_suite,
            to_i64(rec.gpu_layers, "gpu_layers")?,
            to_i64(rec.total_layers, "total_layers")?,
            to_i64(rec.concurrency, "concurrency")?,
            to_i64(rec.context_tokens, "context_tokens")?,
            rec.kv_quant,
            to_i64(rec.peak_vram_mib, "peak_vram_mib")?,
            to_i64(rec.end_vram_mib, "end_vram_mib")?,
            to_i64(rec.peak_ram_mib, "peak_ram_mib")?,
            to_i64(rec.end_ram_mib, "end_ram_mib")?,
            rec.aggregate_tok_s,
            rec.per_agent_tok_s,
            rec.p95_latency_ms,
            rec.completed_answer_rate,
            rec.task_accuracy,
            rec.stability_score,
            rec.gpu_temp_c
                .map(|t| to_i64(t, "gpu_temp_c"))
                .transpose()?,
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
        cpu_model: v["cpu_model"].as_str().unwrap_or("").to_string(),
        gpu_arch: v["gpu_arch"].as_str().unwrap_or("").to_string(),
        gpu_name: v["gpu_name"].as_str().unwrap_or("cpu-only").to_string(),
        ram_total_mib: req_u64(v, "ram_total_mib")?,
        vram_total_mib: req_u64(v, "vram_total_mib")?,
        mem_bandwidth_gb_s: v["mem_bandwidth_gb_s"].as_f64(),
        gpu_power_limit_w: v["gpu_power_limit_w"].as_f64(),
        driver_version: v["driver_version"].as_str().unwrap_or("").to_string(),
        engine: req_str(v, "engine")?,
        engine_version: v["engine_version"].as_str().unwrap_or("").to_string(),
        model: req_str(v, "model")?,
        model_format: v["model_format"].as_str().unwrap_or("").to_string(),
        model_sha256: v["model_sha256"].as_str().unwrap_or("").to_string(),
        quant: req_str(v, "quant")?,
        prompt_suite: v["prompt_suite"].as_str().unwrap_or("").to_string(),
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

/// Configurable multi-objective weights for advisory closed-loop ranking.
#[derive(Clone, Copy, Debug)]
pub struct ObjectiveWeights {
    pub accuracy: f64,
    pub completion: f64,
    pub aggregate_throughput: f64,
    pub per_agent_throughput: f64,
    pub latency: f64,
    pub memory_headroom: f64,
    pub thermal_headroom: f64,
    pub energy_efficiency: f64,
    pub stability: f64,
}

impl ObjectiveWeights {
    pub fn for_profile(name: &str) -> Self {
        match name.trim().to_lowercase().as_str() {
            "quality-first" | "quality" => Self {
                accuracy: 0.35,
                completion: 0.25,
                aggregate_throughput: 0.08,
                per_agent_throughput: 0.08,
                latency: 0.04,
                memory_headroom: 0.06,
                thermal_headroom: 0.04,
                energy_efficiency: 0.02,
                stability: 0.08,
            },
            "throughput-first" | "throughput" => Self {
                accuracy: 0.12,
                completion: 0.16,
                aggregate_throughput: 0.30,
                per_agent_throughput: 0.16,
                latency: 0.08,
                memory_headroom: 0.06,
                thermal_headroom: 0.04,
                energy_efficiency: 0.02,
                stability: 0.06,
            },
            "eco-thermal" | "eco" => Self {
                accuracy: 0.16,
                completion: 0.18,
                aggregate_throughput: 0.08,
                per_agent_throughput: 0.08,
                latency: 0.05,
                memory_headroom: 0.14,
                thermal_headroom: 0.14,
                energy_efficiency: 0.10,
                stability: 0.07,
            },
            _ => Self::default(),
        }
    }
}

/// Safe dry-run promotion guard: rejects candidates that regress accuracy,
/// completion rate, thermal margin, or stability relative to an active baseline.
pub fn evaluate_promotion_guard(baseline: &Value, candidate: &Value, max_temp_c: u64) -> Value {
    let base_comp = baseline["completed_answer_rate"].as_f64().unwrap_or(0.0);
    let cand_comp = candidate["completed_answer_rate"].as_f64().unwrap_or(0.0);
    let base_acc = baseline["task_accuracy"].as_f64();
    let cand_acc = candidate["task_accuracy"].as_f64();
    let cand_temp = candidate["gpu_temp_c"].as_u64();
    let mut blocks: Vec<&'static str> = Vec::new();
    if cand_comp + 0.02 < base_comp {
        blocks.push("completed_answer_rate_regressed");
    }
    if let (Some(ba), Some(ca)) = (base_acc, cand_acc) {
        if ca + 0.02 < ba {
            blocks.push("task_accuracy_regressed");
        }
    }
    if cand_temp.is_some_and(|t| t >= max_temp_c) {
        blocks.push("thermal_limit_exceeded");
    }
    if candidate["evidence_class"].as_str() != Some("physical-measured") {
        blocks.push("requires_physical_measured_evidence_for_promotion");
    }
    json!({
        "promote": blocks.is_empty(),
        "rollback_required": !blocks.is_empty(),
        "blocking_reasons": blocks,
        "advisory_only": true
    })
}

/// Constrained closed-loop tuning cycle:
/// Observe -> Propose -> Validate safety/resources -> Compare -> Promote or Rollback.
/// Persists every decision in SQLite `tuning_decisions`. Never allows synthetic/mock
/// evidence to authorize physical promotion.
pub fn run_closed_loop_tune(
    db_path: &Path,
    hardware_key: &str,
    objective_profile: &str,
    max_temp_c: u64,
    min_vram_headroom_mib: u64,
    min_ram_headroom_mib: u64,
) -> crate::Result<Value> {
    let adv = propose_advisory_for_suite(
        db_path,
        hardware_key,
        None,
        max_temp_c,
        min_vram_headroom_mib,
        min_ram_headroom_mib,
    )?;
    let _weights = ObjectiveWeights::for_profile(objective_profile);
    let db = open_db(db_path)?;
    let now = to_i64(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        "decided_at",
    )?;

    let proposed = &adv["proposed"];
    let (action, reasons, cand_model, cand_conc, cand_kv, score) = if proposed.is_null() {
        (
            "ROLLBACK_NO_VERIFIED_CANDIDATE",
            vec!["no_physical_measured_safe_candidate_for_hardware".to_string()],
            None,
            None,
            None,
            None,
        )
    } else {
        let baseline = adv["physical_measured_candidates"]
            .as_array()
            .and_then(|a| a.last())
            .unwrap_or(proposed);
        let guard = evaluate_promotion_guard(baseline, proposed, max_temp_c);
        if guard["promote"].as_bool() == Some(true) {
            (
                "PROMOTED_ADVISORY",
                vec!["passed_safety_thermal_and_accuracy_guard".to_string()],
                proposed["model"].as_str().map(str::to_string),
                proposed["concurrency"].as_i64(),
                proposed["kv_quant"].as_str().map(str::to_string),
                proposed["composite_score"].as_f64(),
            )
        } else {
            let bl: Vec<String> = guard["blocking_reasons"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            (
                "ROLLBACK_GUARD_BLOCKED",
                bl,
                proposed["model"].as_str().map(str::to_string),
                proposed["concurrency"].as_i64(),
                proposed["kv_quant"].as_str().map(str::to_string),
                proposed["composite_score"].as_f64(),
            )
        }
    };

    db.execute(
        "insert into tuning_decisions (
            decided_at, hardware_key, objective_profile, action,
            candidate_model, candidate_concurrency, candidate_kv_quant,
            composite_score, reasons
        ) values (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            now,
            hardware_key,
            objective_profile,
            action,
            cand_model,
            cand_conc,
            cand_kv,
            score,
            serde_json::to_string(&reasons)?,
        ],
    )?;

    let mut hist_stmt = db.prepare(
        "select decided_at, objective_profile, action, candidate_model, candidate_concurrency, candidate_kv_quant, composite_score, reasons
         from tuning_decisions where hardware_key = ?1 order by id desc limit 10",
    )?;
    let history: Vec<Value> = hist_stmt
        .query_map(params![hardware_key], |r| {
            Ok(json!({
                "decided_at": r.get::<_, i64>(0)?,
                "objective_profile": r.get::<_, String>(1)?,
                "action": r.get::<_, String>(2)?,
                "candidate_model": r.get::<_, Option<String>>(3)?,
                "candidate_concurrency": r.get::<_, Option<i64>>(4)?,
                "candidate_kv_quant": r.get::<_, Option<String>>(5)?,
                "composite_score": r.get::<_, Option<f64>>(6)?,
                "reasons": r.get::<_, String>(7)?
            }))
        })?
        .filter_map(std::result::Result::ok)
        .collect();

    Ok(json!({
        "hardware_key": hardware_key,
        "objective_profile": objective_profile,
        "decision_action": action,
        "reasons": reasons,
        "proposed": proposed,
        "history": history,
        "advisory_only": true
    }))
}

impl Default for ObjectiveWeights {
    fn default() -> Self {
        Self {
            accuracy: 0.20,
            completion: 0.20,
            aggregate_throughput: 0.16,
            per_agent_throughput: 0.12,
            latency: 0.06,
            memory_headroom: 0.08,
            thermal_headroom: 0.05,
            energy_efficiency: 0.05,
            stability: 0.08,
        }
    }
}

/// Multi-objective score that NEVER substitutes completed_answer_rate for task_accuracy
/// and accounts for thermal headroom and energy efficiency when measured.
#[allow(clippy::too_many_arguments)]
pub fn composite_score_multi_objective(
    aggregate_tok_s: f64,
    per_agent_tok_s: f64,
    p95_latency_ms: f64,
    completed_answer_rate: f64,
    task_accuracy: Option<f64>,
    stability_score: f64,
    vram_headroom_ratio: f64,
    ram_headroom_ratio: f64,
    gpu_temp_c: Option<i64>,
    max_temp_c: u64,
    gpu_power_w: Option<f64>,
    w: ObjectiveWeights,
) -> f64 {
    let latency_factor = (5000.0 / p95_latency_ms.max(100.0)).min(1.5) * w.latency;
    let throughput_factor = (aggregate_tok_s / 50.0).min(1.5) * w.aggregate_throughput
        + (per_agent_tok_s / 20.0).min(1.5) * w.per_agent_throughput;
    let accuracy_bonus = task_accuracy.map_or(0.0, |a| a * w.accuracy);
    let reliability_factor = completed_answer_rate * w.completion + stability_score * w.stability;
    let headroom_factor = (vram_headroom_ratio.clamp(0.0, 0.25)
        + ram_headroom_ratio.clamp(0.0, 0.25))
        * 2.0
        * w.memory_headroom;
    let thermal_factor = gpu_temp_c
        .map(|t| {
            let margin = (max_temp_c as f64 - t as f64).clamp(0.0, 30.0) / 30.0;
            margin * w.thermal_headroom
        })
        .unwrap_or(0.0);
    let energy_factor = gpu_power_w
        .filter(|&p| p.is_finite() && p > 0.0)
        .map(|p| ((aggregate_tok_s / p) / 2.0).min(1.5) * w.energy_efficiency)
        .unwrap_or(0.0);
    ((reliability_factor
        + accuracy_bonus
        + throughput_factor
        + headroom_factor
        + latency_factor
        + thermal_factor
        + energy_factor)
        * 1000.0)
        .round()
        / 1000.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParetoCandidate {
    pub id: String,
    pub accuracy: f64,
    pub correct_tasks_per_sec: f64,
    pub peak_vram_mib: u64,
    pub p95_latency_ms: f64,
    pub stability: f64,
}

impl ParetoCandidate {
    /// Returns true if `self` Pareto-dominates `other` (at least as good on all
    /// objectives and strictly better on at least one).
    pub fn dominates(&self, other: &Self) -> bool {
        let ge_all = self.accuracy >= other.accuracy
            && self.correct_tasks_per_sec >= other.correct_tasks_per_sec
            && self.peak_vram_mib <= other.peak_vram_mib
            && self.p95_latency_ms <= other.p95_latency_ms
            && self.stability >= other.stability;
        let gt_one = self.accuracy > other.accuracy
            || self.correct_tasks_per_sec > other.correct_tasks_per_sec
            || self.peak_vram_mib < other.peak_vram_mib
            || self.p95_latency_ms < other.p95_latency_ms
            || self.stability > other.stability;
        ge_all && gt_one
    }
}

/// Mission 8 (v0.0.2): Exact non-dominated Pareto frontier over verified
/// accuracy, useful throughput, peak VRAM, latency, and stability.
pub fn compute_pareto_frontier(candidates: &[ParetoCandidate]) -> Vec<ParetoCandidate> {
    let mut front = Vec::new();
    for (i, cand) in candidates.iter().enumerate() {
        let dominated = candidates
            .iter()
            .enumerate()
            .any(|(j, other)| i != j && other.dominates(cand));
        if !dominated {
            front.push(cand.clone());
        }
    }
    front.sort_by(|a, b| {
        b.accuracy
            .total_cmp(&a.accuracy)
            .then_with(|| b.correct_tasks_per_sec.total_cmp(&a.correct_tasks_per_sec))
    });
    front
}

pub fn pareto_frontier_json(candidates: &[ParetoCandidate]) -> Value {
    let front = compute_pareto_frontier(candidates);
    json!({
        "total_candidates": candidates.len(),
        "pareto_optimal_count": front.len(),
        "frontier": front.iter().map(|c| json!({
            "id": c.id,
            "accuracy": c.accuracy,
            "correct_tasks_per_sec": c.correct_tasks_per_sec,
            "peak_vram_mib": c.peak_vram_mib,
            "p95_latency_ms": c.p95_latency_ms,
            "stability": c.stability
        })).collect::<Vec<_>>()
    })
}

pub fn propose_advisory_for_suite(
    db_path: &Path,
    hardware_key: &str,
    prompt_suite: Option<&str>,
    max_temp_c: u64,
    min_vram_headroom_mib: u64,
    min_ram_headroom_mib: u64,
) -> crate::Result<Value> {
    let db = open_db(db_path)?;
    // Determine comparable prompt suite without mixing incompatible suites.
    let target_suite: Option<String> = match prompt_suite {
        Some(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => db
            .query_row(
                "select prompt_suite from benchmark_evidence_v2
                 where hardware_key = ?1 and status = 'PASS'
                   and evidence_class in ('physical-measured', 'operator-attested')
                 order by recorded_at desc limit 1",
                params![hardware_key],
                |r| r.get::<_, String>(0),
            )
            .ok(),
    };

    let Some(suite) = target_suite else {
        return Ok(json!({
            "advisory_only": true,
            "hardware_key": hardware_key,
            "prompt_suite": Value::Null,
            "total_recorded_runs_for_hardware": 0,
            "safe_candidates_count": 0,
            "proposed": Value::Null,
            "physical_measured_candidates": [],
            "operator_attested_candidates": [],
            "reason": "No verified physical/operator-attested safe benchmark runs recorded for this hardware identity"
        }));
    };

    let mut stmt = db.prepare(
        "select recorded_at, environment_label, evidence_class, provenance, engine, engine_version,
                model, model_format, model_sha256, quant, prompt_suite, gpu_layers, total_layers,
                concurrency, context_tokens, kv_quant, peak_vram_mib, end_vram_mib, vram_total_mib,
                peak_ram_mib, end_ram_mib, ram_total_mib, aggregate_tok_s, per_agent_tok_s,
                p95_latency_ms, completed_answer_rate, task_accuracy, stability_score, gpu_temp_c,
                gpu_power_w
         from benchmark_evidence_v2
         where hardware_key = ?1
           and prompt_suite = ?2
           and status = 'PASS'
           and evidence_class in ('physical-measured', 'operator-attested')
           and completed_answer_rate >= 0.80
           and (ram_total_mib - peak_ram_mib) >= ?3
           and (vram_total_mib = 0 or (gpu_temp_c is not null and gpu_temp_c < ?4 and (vram_total_mib - peak_vram_mib) >= ?5))",
    )?;
    let mut physical: Vec<(f64, Value)> = Vec::new();
    let mut attested: Vec<(f64, Value)> = Vec::new();
    let rows = stmt.query_map(
        params![
            hardware_key,
            suite,
            to_i64(min_ram_headroom_mib, "min_ram_headroom_mib")?,
            to_i64(max_temp_c, "max_temp_c")?,
            to_i64(min_vram_headroom_mib, "min_vram_headroom_mib")?,
        ],
        |r| {
            let ev_class: String = r.get(2)?;
            let peak_vram: i64 = r.get(16)?;
            let end_vram: i64 = r.get(17)?;
            let vram_total: i64 = r.get(18)?;
            let peak_ram: i64 = r.get(19)?;
            let end_ram: i64 = r.get(20)?;
            let ram_total: i64 = r.get(21)?;
            let agg: f64 = r.get(22)?;
            let per_ag: f64 = r.get(23)?;
            let p95: f64 = r.get(24)?;
            let ans_rate: f64 = r.get(25)?;
            let acc: Option<f64> = r.get(26)?;
            let stab: f64 = r.get(27)?;
            let free_vram = (vram_total - peak_vram).max(0);
            let free_ram = (ram_total - peak_ram).max(0);
            let vram_ratio = if vram_total > 0 {
                free_vram as f64 / vram_total as f64
            } else {
                0.15
            };
            let ram_ratio = if ram_total > 0 {
                free_ram as f64 / ram_total as f64
            } else {
                0.0
            };
            let gpu_temp: Option<i64> = r.get(28)?;
            let gpu_power: Option<f64> = r.get(29)?;
            let score = composite_score_multi_objective(
                agg,
                per_ag,
                p95,
                ans_rate,
                acc,
                stab,
                vram_ratio,
                ram_ratio,
                gpu_temp,
                max_temp_c,
                gpu_power,
                ObjectiveWeights::default(),
            );
            let tok_per_watt = gpu_power
                .filter(|&p| p.is_finite() && p > 0.0)
                .map(|p| ((agg / p) * 1000.0).round() / 1000.0);
            let item = json!({
                "composite_score": score,
                "tok_per_watt": tok_per_watt,
                "recorded_at": r.get::<_, i64>(0)?,
                "environment_label": r.get::<_, String>(1)?,
                "evidence_class": ev_class,
                "provenance": r.get::<_, String>(3)?,
                "engine": r.get::<_, String>(4)?,
                "engine_version": r.get::<_, String>(5)?,
                "model": r.get::<_, String>(6)?,
                "model_format": r.get::<_, String>(7)?,
                "model_sha256": r.get::<_, String>(8)?,
                "quant": r.get::<_, String>(9)?,
                "prompt_suite": r.get::<_, String>(10)?,
                "gpu_layers": r.get::<_, i64>(11)?,
                "total_layers": r.get::<_, i64>(12)?,
                "concurrency": r.get::<_, i64>(13)?,
                "context_tokens": r.get::<_, i64>(14)?,
                "kv_quant": r.get::<_, String>(15)?,
                "peak_vram_mib": peak_vram,
                "end_vram_mib": end_vram,
                "peak_vram_free_mib": free_vram,
                "peak_ram_mib": peak_ram,
                "end_ram_mib": end_ram,
                "peak_ram_free_mib": free_ram,
                "aggregate_tok_s": agg,
                "per_agent_tok_s": per_ag,
                "p95_latency_ms": p95,
                "completed_answer_rate": ans_rate,
                "task_accuracy": acc,
                "stability_score": stab,
                "gpu_temp_c": r.get::<_, Option<i64>>(28)?,
                "gpu_power_w": r.get::<_, Option<f64>>(29)?
            });
            Ok((score, item))
        },
    )?;
    for row in rows {
        let (sc, item) = row?;
        if item["evidence_class"] == "physical-measured" {
            physical.push((sc, item));
        } else {
            attested.push((sc, item));
        }
    }
    physical.sort_by(|a, b| b.0.total_cmp(&a.0));
    attested.sort_by(|a, b| b.0.total_cmp(&a.0));
    let phys_top: Vec<Value> = physical.into_iter().take(5).map(|(_, v)| v).collect();
    let att_top: Vec<Value> = attested.into_iter().take(5).map(|(_, v)| v).collect();
    let best = phys_top.first().or_else(|| att_top.first()).cloned();

    let total_for_hw: i64 = db.query_row(
        "select count(*) from benchmark_evidence_v2 where hardware_key = ?1",
        params![hardware_key],
        |r| r.get(0),
    )?;

    Ok(json!({
        "advisory_only": true,
        "hardware_key": hardware_key,
        "prompt_suite": suite,
        "total_recorded_runs_for_hardware": total_for_hw,
        "safe_candidates_count": phys_top.len() + att_top.len(),
        "ranking_policy": "multi-factor per-suite (completed_answer_rate separate from measured task_accuracy, stability, peak RAM & VRAM headroom, throughput, latency); physical-measured prioritized over operator-attested",
        "constraints": {
            "max_temp_c": max_temp_c,
            "min_vram_headroom_mib": min_vram_headroom_mib,
            "min_ram_headroom_mib": min_ram_headroom_mib,
            "min_completed_answer_rate": 0.80
        },
        "proposed": best,
        "physical_measured_candidates": phys_top,
        "operator_attested_candidates": att_top
    }))
}

pub fn propose_advisory(
    db_path: &Path,
    hardware_key: &str,
    max_temp_c: u64,
    min_vram_headroom_mib: u64,
) -> crate::Result<Value> {
    propose_advisory_for_suite(
        db_path,
        hardware_key,
        None,
        max_temp_c,
        min_vram_headroom_mib,
        4096,
    )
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
        suite: &str,
    ) -> BenchmarkRecord {
        BenchmarkRecord {
            hardware_key: "linux|Tesla T4|arch7.5|vram15360|ram52214|cpu8".into(),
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
            engine_version: "ggml-cuda-sm75-b5120".into(),
            model: "Qwen3.5-35B-A3B".into(),
            model_format: "GGUF".into(),
            model_sha256: "3b46d1066bc91cc2d613e3bc22ce691dd77e6f0d33c9060690d24ce6de494375".into(),
            quant: "Q4_K_M".into(),
            prompt_suite: suite.into(),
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
            task_accuracy: None,
            stability_score: 0.98,
            gpu_temp_c: Some(61),
            gpu_power_w: Some(42.14),
            status: "PASS".into(),
        }
    }

    #[test]
    fn optimizer_rejects_incomplete_physical_fixtures_and_bad_bounds() {
        let mut bad_sha = sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured", "suite-a");
        bad_sha.model_sha256 = "unknown".into();
        assert!(validate_record(&bad_sha).is_err());

        let mut bad_driver =
            sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured", "suite-a");
        bad_driver.driver_version = "unknown".into();
        assert!(validate_record(&bad_driver).is_err());

        let mut bad_ram = sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured", "suite-a");
        bad_ram.peak_ram_mib = bad_ram.ram_total_mib + 1;
        assert!(validate_record(&bad_ram).is_err());

        let mut bad_i64 = sample_t4_record(25, 14311, 43.47, 1.0, "physical-measured", "suite-a");
        bad_i64.ram_total_mib = u64::MAX;
        assert!(validate_record(&bad_i64).is_err());
    }

    #[test]
    fn optimizer_separates_suites_provenance_and_accuracy() {
        let tmp = std::env::temp_dir().join(format!(
            "orchestra-opt-v4-{}.db",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let t4_key = "linux|Tesla T4|arch7.5|vram15360|ram52214|cpu8";

        record_run(
            &tmp,
            &sample_t4_record(25, 14311, 43.47, 0.98, "physical-measured", "suite-a"),
        )
        .unwrap();
        record_run(
            &tmp,
            &sample_t4_record(24, 13839, 99.0, 1.0, "operator-attested", "suite-b"),
        )
        .unwrap();

        let prop_a =
            propose_advisory_for_suite(&tmp, t4_key, Some("suite-a"), 85, 512, 4096).unwrap();
        assert_eq!(prop_a["prompt_suite"], "suite-a");
        assert_eq!(prop_a["proposed"]["gpu_layers"], 25);
        assert!(prop_a["proposed"]["task_accuracy"].is_null());
        assert_eq!(
            prop_a["physical_measured_candidates"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            prop_a["operator_attested_candidates"]
                .as_array()
                .unwrap()
                .len(),
            0
        );

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn pareto_frontier_eliminates_dominated_configurations() {
        let cands = vec![
            ParetoCandidate {
                id: "fast-high-acc".into(),
                accuracy: 0.953,
                correct_tasks_per_sec: 0.601,
                peak_vram_mib: 7311,
                p95_latency_ms: 6573.0,
                stability: 1.0,
            },
            ParetoCandidate {
                id: "strictly-dominated".into(),
                accuracy: 0.812,
                correct_tasks_per_sec: 0.187,
                peak_vram_mib: 7311,
                p95_latency_ms: 17713.0,
                stability: 0.95,
            },
            ParetoCandidate {
                id: "ultra-fast-direct".into(),
                accuracy: 0.477,
                correct_tasks_per_sec: 0.886,
                peak_vram_mib: 7307,
                p95_latency_ms: 523.0,
                stability: 1.0,
            },
        ];
        let front = compute_pareto_frontier(&cands);
        assert_eq!(front.len(), 2);
        assert!(front.iter().any(|c| c.id == "fast-high-acc"));
        assert!(front.iter().any(|c| c.id == "ultra-fast-direct"));
        assert!(!front.iter().any(|c| c.id == "strictly-dominated"));
    }
}
