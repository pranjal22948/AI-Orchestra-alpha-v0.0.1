// SPDX-License-Identifier: Apache-2.0
//! Generation V-VI (Sections 29 & 45): Confidence Calibration (Brier Score &
//! Expected Calibration Error) and Autonomous Experimentation Budget Controller.
#![allow(dead_code)]

use serde_json::{json, Value};

/// Computes Brier score `mean((p_i - y_i)^2)` and 5-bin Expected Calibration Error
/// comparing predicted confidence `p_i in [0, 1]` against verified correctness `y_i`.
pub fn calibration_metrics(samples: &[(f64, bool)]) -> Value {
    if samples.is_empty() {
        return json!({
            "sample_count": 0,
            "brier_score": Value::Null,
            "ece_5bin": Value::Null,
            "status": "inconclusive_no_samples"
        });
    }
    let n = samples.len() as f64;
    let mut brier_sum = 0.0;
    let mut bin_counts = [0usize; 5];
    let mut bin_conf = [0.0f64; 5];
    let mut bin_acc = [0.0f64; 5];

    for &(raw_p, ok) in samples {
        let p = raw_p.clamp(0.0, 1.0);
        let y = if ok { 1.0 } else { 0.0 };
        brier_sum += (p - y).powi(2);
        let idx = ((p * 5.0).floor() as usize).min(4);
        bin_counts[idx] += 1;
        bin_conf[idx] += p;
        bin_acc[idx] += y;
    }

    let mut ece = 0.0;
    for i in 0..5 {
        if bin_counts[i] > 0 {
            let c = bin_counts[i] as f64;
            ece += (c / n) * ((bin_acc[i] / c) - (bin_conf[i] / c)).abs();
        }
    }

    json!({
        "sample_count": samples.len(),
        "brier_score": ((brier_sum / n) * 10000.0).round() / 10000.0,
        "ece_5bin": (ece * 10000.0).round() / 10000.0,
        "status": "calibrated_from_verified_outcomes"
    })
}

#[derive(Clone, Debug)]
pub struct ExperimentBudget {
    pub max_compute_units: f64,
    pub used_compute_units: f64,
    pub max_trials: u32,
    pub completed_trials: u32,
    pub consecutive_non_improving: u32,
    pub early_stop_patience: u32,
}

impl ExperimentBudget {
    pub fn should_continue(&self) -> (bool, &'static str) {
        if self.used_compute_units >= self.max_compute_units {
            return (false, "compute_unit_budget_exhausted");
        }
        if self.completed_trials >= self.max_trials {
            return (false, "max_trials_reached");
        }
        if self.consecutive_non_improving >= self.early_stop_patience {
            return (false, "early_stopped_unproductive_experiment");
        }
        (true, "budget_available")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brier_score_distinguishes_well_calibrated_from_overconfident() {
        let good = calibration_metrics(&[(0.9, true), (0.9, true), (0.1, false), (0.1, false)]);
        let bad = calibration_metrics(&[(0.95, false), (0.95, false), (0.95, false)]);
        assert!(good["brier_score"].as_f64().unwrap() < 0.05);
        assert!(bad["brier_score"].as_f64().unwrap() > 0.80);
    }

    #[test]
    fn experiment_budget_stops_unproductive_runs_early() {
        let mut b = ExperimentBudget {
            max_compute_units: 40.0,
            used_compute_units: 2.0,
            max_trials: 10,
            completed_trials: 3,
            consecutive_non_improving: 3,
            early_stop_patience: 3,
        };
        assert_eq!(
            b.should_continue(),
            (false, "early_stopped_unproductive_experiment")
        );
        b.consecutive_non_improving = 0;
        assert_eq!(b.should_continue(), (true, "budget_available"));
    }
}
