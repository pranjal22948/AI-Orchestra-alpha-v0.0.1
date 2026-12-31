// SPDX-License-Identifier: Apache-2.0
//! AI Orchestra 2.0 — Echo Voice / Audio Opt-In Interface & Capability Matrix.
//!
//! Security & offline invariants:
//! - Disabled by default (`enabled: false`).
//! - Zero automatic model downloads (`models_downloaded: false`).
//! - Zero continuous microphone capture (`continuous_capture: false` always).
//! - Explicitly reports offline blocker `"whisper-rs/kokoro not bundled offline"`
//!   until verified local offline voice dependencies are installed.
#![allow(dead_code)]

use serde_json::{json, Value};
use std::path::PathBuf;

pub const ECHO_OFFLINE_BLOCKER: &str = "whisper-rs/kokoro not bundled offline";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EchoCapabilities {
    pub stt_backend: Option<String>,
    pub tts_backend: Option<String>,
    pub ptt_supported: bool,
    pub barge_in_supported: bool,
    pub continuous_capture: bool,
    pub enabled: bool,
    pub models_downloaded: bool,
    pub blocker: String,
}

impl EchoCapabilities {
    pub fn default_offline() -> Self {
        Self {
            stt_backend: None,
            tts_backend: None,
            ptt_supported: false,
            barge_in_supported: false,
            continuous_capture: false,
            enabled: false,
            models_downloaded: false,
            blocker: ECHO_OFFLINE_BLOCKER.to_string(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "module": "echo",
            "opt_in": true,
            "enabled": self.enabled,
            "stt_backend": self.stt_backend,
            "tts_backend": self.tts_backend,
            "ptt_supported": self.ptt_supported,
            "barge_in_supported": self.barge_in_supported,
            "continuous_capture": false, // Non-negotiable invariant: never activate continuous mic capture.
            "models_downloaded": self.models_downloaded,
            "blocker": self.blocker,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EchoConfig {
    pub enabled: bool,
    pub push_to_talk_only: bool,
    pub continuous_capture: bool,
    pub stt_model_path: Option<PathBuf>,
    pub tts_model_path: Option<PathBuf>,
}

pub fn capabilities() -> EchoCapabilities {
    EchoCapabilities::default_offline()
}

pub fn capabilities_json() -> Value {
    capabilities().to_json()
}

/// Validate an explicit Echo opt-in session request. Fails closed unless
/// explicitly enabled, push-to-talk only, non-continuous, and backed by
/// verified pre-existing local model files (never downloads).
pub fn validate_opt_in(cfg: &EchoConfig) -> Result<EchoCapabilities, String> {
    if !cfg.enabled {
        return Err("Echo voice interface is opt-in and disabled by default".into());
    }
    if cfg.continuous_capture {
        return Err("continuous microphone capture is forbidden; push-to-talk only".into());
    }
    if !cfg.push_to_talk_only {
        return Err("Echo requires explicit push_to_talk_only = true".into());
    }
    let stt_ok = cfg.stt_model_path.as_ref().is_some_and(|p| p.is_file());
    let tts_ok = cfg.tts_model_path.as_ref().is_some_and(|p| p.is_file());
    if !stt_ok && !tts_ok {
        return Err(format!(
            "Echo unavailable without pre-staged local models ({ECHO_OFFLINE_BLOCKER})"
        ));
    }
    Err(format!(
        "Echo runtime backends unavailable ({ECHO_OFFLINE_BLOCKER})"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_defaults_are_disabled_zero_download_and_zero_continuous_capture() {
        let caps = capabilities();
        assert!(!caps.enabled);
        assert!(!caps.continuous_capture);
        assert!(!caps.models_downloaded);
        assert!(!caps.ptt_supported);
        assert!(!caps.barge_in_supported);
        assert_eq!(caps.stt_backend, None);
        assert_eq!(caps.tts_backend, None);
        assert_eq!(caps.blocker, "whisper-rs/kokoro not bundled offline");

        let j = capabilities_json();
        assert_eq!(j["enabled"], false);
        assert_eq!(j["continuous_capture"], false);
        assert_eq!(j["models_downloaded"], false);
        assert_eq!(j["blocker"], "whisper-rs/kokoro not bundled offline");
    }

    #[test]
    fn echo_validate_opt_in_rejects_continuous_capture_and_missing_offline_backends() {
        let default_cfg = EchoConfig::default();
        assert!(validate_opt_in(&default_cfg).is_err());

        let cont_cfg = EchoConfig {
            enabled: true,
            push_to_talk_only: true,
            continuous_capture: true,
            stt_model_path: None,
            tts_model_path: None,
        };
        let err = validate_opt_in(&cont_cfg).unwrap_err();
        assert!(err.contains("continuous"));

        let missing_models = EchoConfig {
            enabled: true,
            push_to_talk_only: true,
            continuous_capture: false,
            stt_model_path: None,
            tts_model_path: None,
        };
        let err2 = validate_opt_in(&missing_models).unwrap_err();
        assert!(err2.contains("whisper-rs/kokoro"));
    }
}
