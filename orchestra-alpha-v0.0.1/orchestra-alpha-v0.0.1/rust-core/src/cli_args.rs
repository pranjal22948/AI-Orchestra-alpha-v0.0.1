//! Strict CLI option parser with explicit positional boundaries (SEC-01).
//!
//! Operates ONLY on the option slice after fixed positional arguments, rejecting
//! duplicate flags, unknown options, and missing option values so untrusted
//! positional arguments (prompts, model names, paths) are never parsed as flags.

use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub(crate) struct CliOutcome {
    pub(crate) output: Value,
    pub(crate) exit_code: i32,
}

impl CliOutcome {
    pub(crate) fn ok(output: Value) -> Self {
        Self {
            output,
            exit_code: 0,
        }
    }

    pub(crate) fn with_exit(output: Value, exit_code: i32) -> Self {
        Self { output, exit_code }
    }
}

pub(crate) struct ParsedCliFlags {
    values: HashMap<String, String>,
    multi_values: HashMap<String, Vec<String>>,
    bools: HashSet<String>,
}

impl ParsedCliFlags {
    pub(crate) fn get(&self, name: &str) -> Option<String> {
        self.values.get(name).cloned()
    }

    pub(crate) fn get_all(&self, name: &str) -> Vec<String> {
        self.multi_values.get(name).cloned().unwrap_or_default()
    }

    pub(crate) fn require(&self, name: &str, context: &str) -> Result<String, String> {
        self.get(name)
            .ok_or_else(|| format!("{context} requires {name}"))
    }

    pub(crate) fn get_u64_or(
        &self,
        name: &str,
        default: u64,
        context: &str,
    ) -> Result<u64, String> {
        match self.get(name) {
            Some(raw) => raw
                .parse::<u64>()
                .map_err(|_| format!("{context} {name} must be an unsigned integer")),
            None => Ok(default),
        }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.bools.contains(name)
    }
}

pub(crate) fn parse_cli_flags(
    opts: &[String],
    allowed_values: &[&str],
    allowed_bools: &[&str],
) -> Result<ParsedCliFlags, String> {
    parse_cli_flags_multi(opts, allowed_values, &[], allowed_bools)
}

pub(crate) fn parse_cli_flags_multi(
    opts: &[String],
    allowed_values: &[&str],
    allowed_multi: &[&str],
    allowed_bools: &[&str],
) -> Result<ParsedCliFlags, String> {
    let mut values = HashMap::new();
    let mut multi_values: HashMap<String, Vec<String>> = HashMap::new();
    let mut bools = HashSet::new();
    let mut i = 0usize;
    while i < opts.len() {
        let tok = opts[i].as_str();
        if allowed_bools.contains(&tok) {
            if !bools.insert(tok.to_string()) {
                return Err(format!("duplicate CLI flag: {tok}"));
            }
            i += 1;
        } else if allowed_values.contains(&tok) {
            if values.contains_key(tok) {
                return Err(format!("duplicate CLI option: {tok}"));
            }
            let Some(val) = opts.get(i + 1) else {
                return Err(format!("missing value for CLI option: {tok}"));
            };
            values.insert(tok.to_string(), val.clone());
            i += 2;
        } else if allowed_multi.contains(&tok) {
            let Some(val) = opts.get(i + 1) else {
                return Err(format!("missing value for CLI option: {tok}"));
            };
            multi_values
                .entry(tok.to_string())
                .or_default()
                .push(val.clone());
            i += 2;
        } else {
            return Err(format!("unexpected CLI option or argument: {tok}"));
        }
    }
    Ok(ParsedCliFlags {
        values,
        multi_values,
        bools,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec01_cli_flag_parser_blocks_injection_duplicates_and_unknown_options() {
        // Positional prompt that looks like a trusted flag is never passed into opts slice
        let argv = vec![
            "ollama-stream".to_string(),
            "--url".to_string(),
            "http://evil.invalid".to_string(),
            "--timeout-ms".to_string(),
            "5000".to_string(),
        ];
        let parsed = parse_cli_flags(
            &argv[3..],
            &["--url", "--timeout-ms", "--policy", "--audit"],
            &[],
        )
        .expect("valid options after positionals should parse");
        assert_eq!(parsed.get("--url"), None);
        assert_eq!(parsed.get("--timeout-ms").as_deref(), Some("5000"));

        // Duplicate sensitive flag rejected
        let dup = vec![
            "--policy".to_string(),
            "/a.json".to_string(),
            "--policy".to_string(),
            "/b.json".to_string(),
        ];
        assert!(parse_cli_flags(&dup, &["--policy"], &[]).is_err());

        // Unexpected option rejected
        let unk = vec!["--evil-flag".to_string(), "1".to_string()];
        assert!(parse_cli_flags(&unk, &["--policy"], &[]).is_err());

        // Missing value rejected
        let missing = vec!["--policy".to_string()];
        assert!(parse_cli_flags(&missing, &["--policy"], &[]).is_err());

        // Duplicate bool flag rejected
        let dup_bool = vec!["--keep-verified".to_string(), "--keep-verified".to_string()];
        assert!(parse_cli_flags(&dup_bool, &[], &["--keep-verified"]).is_err());

        // Bare '--' rejected when trailing positionals are not expected
        let ddash = vec![
            "--".to_string(),
            "--policy".to_string(),
            "/a.json".to_string(),
        ];
        assert!(parse_cli_flags(&ddash, &["--policy"], &[]).is_err());
    }

    #[test]
    fn sec01_cli_flag_parser_preserves_hyphen_values_and_require_errors() {
        let opts = vec![
            "--task".to_string(),
            "--negative -42".to_string(),
            "--reason".to_string(),
            "-1".to_string(),
            "--keep-verified".to_string(),
        ];
        let parsed = parse_cli_flags(
            &opts,
            &["--task", "--reason", "--model"],
            &["--keep-verified"],
        )
        .expect("values starting with hyphen should be accepted as option values");
        assert_eq!(
            parsed.require("--task", "vex add").as_deref(),
            Ok("--negative -42")
        );
        assert_eq!(
            parsed.require("--reason", "vex quarantine").as_deref(),
            Ok("-1")
        );
        assert!(parsed.has("--keep-verified"));
        assert_eq!(
            parsed.require("--model", "vex add").unwrap_err(),
            "vex add requires --model"
        );
    }
}
