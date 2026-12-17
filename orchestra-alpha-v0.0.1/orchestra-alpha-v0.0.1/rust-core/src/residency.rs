//! Mission E (Phase 7): Model Residency Manager.
//!
//! Tracks loaded model residency, VRAM/RAM footprint, load/unload timings, idle
//! duration, switch cooldowns, and admission checks while enforcing the First
//! Ideology (reuse one loaded shared model across specialist agents).
#![allow(dead_code)]

use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResidencyAction {
    ReuseLoaded,
    LoadOnDemand,
    SwitchModel,
    UnloadIdle,
    RejectInsufficientResources,
    DeferSwitchCooldown,
}

impl ResidencyAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ReuseLoaded => "reuse-loaded",
            Self::LoadOnDemand => "load-on-demand",
            Self::SwitchModel => "switch-model",
            Self::UnloadIdle => "unload-idle",
            Self::RejectInsufficientResources => "reject-insufficient-resources",
            Self::DeferSwitchCooldown => "defer-switch-cooldown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LoadedModelState {
    pub model_id: String,
    pub engine: String,
    pub vram_mib: u64,
    pub ram_mib: u64,
    pub loaded_at_secs: u64,
    pub last_used_at_secs: u64,
    pub load_duration_ms: u64,
    pub active_requests: usize,
}

#[derive(Clone, Debug)]
pub struct ResidencyPolicy {
    pub idle_unload_secs: u64,
    pub switch_cooldown_secs: u64,
    pub min_free_ram_mib: u64,
    pub min_free_vram_mib: u64,
}

impl Default for ResidencyPolicy {
    fn default() -> Self {
        Self {
            idle_unload_secs: 300,
            switch_cooldown_secs: 45,
            min_free_ram_mib: 6144,
            min_free_vram_mib: 512,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResidencyManager {
    pub policy: ResidencyPolicy,
    pub loaded: Option<LoadedModelState>,
    pub reuse_count: u64,
    pub switch_count: u64,
    pub eviction_count: u64,
    pub rollback_count: u64,
}

impl ResidencyManager {
    pub fn new(policy: ResidencyPolicy) -> Self {
        Self {
            policy,
            loaded: None,
            reuse_count: 0,
            switch_count: 0,
            eviction_count: 0,
            rollback_count: 0,
        }
    }

    pub fn acquire_shared_model(
        &mut self,
        model_id: &str,
        engine: &str,
        vram_mib: u64,
        ram_mib: u64,
        now_secs: u64,
    ) -> &'static str {
        if let Some(ref mut cur) = self.loaded {
            if cur.model_id == model_id {
                cur.last_used_at_secs = now_secs;
                cur.active_requests = cur.active_requests.saturating_add(1);
                self.reuse_count = self.reuse_count.saturating_add(1);
                return ResidencyAction::ReuseLoaded.as_str();
            }
            self.switch_count = self.switch_count.saturating_add(1);
        }
        self.loaded = Some(LoadedModelState {
            model_id: model_id.to_string(),
            engine: engine.to_string(),
            vram_mib,
            ram_mib,
            loaded_at_secs: now_secs,
            last_used_at_secs: now_secs,
            load_duration_ms: 0,
            active_requests: 1,
        });
        ResidencyAction::LoadOnDemand.as_str()
    }

    pub fn release_request(&mut self, now_secs: u64) {
        if let Some(ref mut cur) = self.loaded {
            cur.active_requests = cur.active_requests.saturating_sub(1);
            cur.last_used_at_secs = now_secs;
        }
    }

    pub fn record_load_rollback(&mut self) {
        self.loaded = None;
        self.rollback_count = self.rollback_count.saturating_add(1);
    }

    pub fn to_state_json(&self) -> Value {
        json!({
            "shared_model_enforced": true,
            "reuse_count": self.reuse_count,
            "switch_count": self.switch_count,
            "eviction_count": self.eviction_count,
            "rollback_count": self.rollback_count,
            "loaded": self.loaded.as_ref().map(|c| json!({
                "model_id": c.model_id,
                "engine": c.engine,
                "vram_mib": c.vram_mib,
                "ram_mib": c.ram_mib,
                "loaded_at_secs": c.loaded_at_secs,
                "last_used_at_secs": c.last_used_at_secs,
                "active_requests": c.active_requests
            }))
        })
    }

    pub fn decide_request(
        &self,
        requested_model: &str,
        req_vram_mib: u64,
        req_ram_mib: u64,
        avail_vram_mib: Option<u64>,
        avail_ram_mib: u64,
        now_secs: u64,
    ) -> Value {
        if let Some(ref cur) = self.loaded {
            if cur.model_id == requested_model {
                return json!({
                    "action": ResidencyAction::ReuseLoaded.as_str(),
                    "model_id": cur.model_id,
                    "reason": "Requested specialist shares already-loaded model (First Ideology: zero reload overhead)",
                    "active_requests": cur.active_requests
                });
            }
            if cur.active_requests > 0 {
                return json!({
                    "action": ResidencyAction::DeferSwitchCooldown.as_str(),
                    "current_model": cur.model_id,
                    "requested_model": requested_model,
                    "reason": "Active specialist requests in flight on current model; refusing abrupt eviction"
                });
            }
            let elapsed_since_load = now_secs.saturating_sub(cur.loaded_at_secs);
            if elapsed_since_load < self.policy.switch_cooldown_secs {
                return json!({
                    "action": ResidencyAction::DeferSwitchCooldown.as_str(),
                    "current_model": cur.model_id,
                    "requested_model": requested_model,
                    "cooldown_remaining_secs": self.policy.switch_cooldown_secs - elapsed_since_load,
                    "reason": "Model switch cooldown active to prevent thrashing"
                });
            }
            // Account for memory freed when unloading current model
            let projected_ram = avail_ram_mib.saturating_add(cur.ram_mib);
            let projected_vram = avail_vram_mib.map(|v| v.saturating_add(cur.vram_mib));
            if !self.fits(req_vram_mib, req_ram_mib, projected_vram, projected_ram) {
                return json!({
                    "action": ResidencyAction::RejectInsufficientResources.as_str(),
                    "requested_model": requested_model,
                    "reason": "Projected RAM/VRAM after unloading current model is insufficient"
                });
            }
            return json!({
                "action": ResidencyAction::SwitchModel.as_str(),
                "evict_model": cur.model_id,
                "load_model": requested_model,
                "reason": "Cooldown elapsed, zero active requests, and projected memory budget admits switch"
            });
        }

        if !self.fits(req_vram_mib, req_ram_mib, avail_vram_mib, avail_ram_mib) {
            return json!({
                "action": ResidencyAction::RejectInsufficientResources.as_str(),
                "requested_model": requested_model,
                "reason": "Insufficient available RAM/VRAM headroom to load requested model safely"
            });
        }
        json!({
            "action": ResidencyAction::LoadOnDemand.as_str(),
            "load_model": requested_model,
            "reason": "No model loaded; memory admission passed for on-demand load"
        })
    }

    pub fn should_unload_idle(&self, now_secs: u64, pending_requests: usize) -> Value {
        if pending_requests > 0 {
            return json!({"unload": false, "reason": "pending_requests_present"});
        }
        let Some(ref cur) = self.loaded else {
            return json!({"unload": false, "reason": "no_model_loaded"});
        };
        if cur.active_requests > 0 {
            return json!({"unload": false, "reason": "active_requests_in_flight"});
        }
        let idle = now_secs.saturating_sub(cur.last_used_at_secs);
        if idle >= self.policy.idle_unload_secs {
            json!({
                "unload": true,
                "action": ResidencyAction::UnloadIdle.as_str(),
                "model_id": cur.model_id,
                "idle_secs": idle
            })
        } else {
            json!({
                "unload": false,
                "idle_secs": idle,
                "remaining_before_unload_secs": self.policy.idle_unload_secs - idle
            })
        }
    }

    fn fits(
        &self,
        req_vram_mib: u64,
        req_ram_mib: u64,
        avail_vram_mib: Option<u64>,
        avail_ram_mib: u64,
    ) -> bool {
        let ram_ok = avail_ram_mib.saturating_sub(req_ram_mib) >= self.policy.min_free_ram_mib
            && avail_ram_mib >= req_ram_mib;
        let vram_ok = if req_vram_mib == 0 {
            true
        } else {
            avail_vram_mib.is_some_and(|v| {
                v >= req_vram_mib && v.saturating_sub(req_vram_mib) >= self.policy.min_free_vram_mib
            })
        };
        ram_ok && vram_ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn residency_reuses_shared_model_and_enforces_cooldown_and_idle_unload() {
        let mut mgr = ResidencyManager::new(ResidencyPolicy::default());
        let d0 = mgr.decide_request("qwen-35b-a3b", 13000, 8000, Some(15000), 32000, 100);
        assert_eq!(d0["action"], "load-on-demand");

        mgr.loaded = Some(LoadedModelState {
            model_id: "qwen-35b-a3b".into(),
            engine: "llama.cpp".into(),
            vram_mib: 13000,
            ram_mib: 8000,
            loaded_at_secs: 100,
            last_used_at_secs: 105,
            load_duration_ms: 4200,
            active_requests: 0,
        });

        let d1 = mgr.decide_request("qwen-35b-a3b", 13000, 8000, Some(2000), 24000, 110);
        assert_eq!(d1["action"], "reuse-loaded");

        let d_cool = mgr.decide_request("other-model", 8000, 4000, Some(2000), 24000, 120);
        assert_eq!(d_cool["action"], "defer-switch-cooldown");

        let d_switch = mgr.decide_request("other-model", 8000, 4000, Some(2000), 24000, 200);
        assert_eq!(d_switch["action"], "switch-model");

        assert_eq!(mgr.should_unload_idle(250, 0)["unload"], false);
        assert_eq!(mgr.should_unload_idle(420, 0)["unload"], true);
        assert_eq!(mgr.should_unload_idle(420, 1)["unload"], false);
    }
}
