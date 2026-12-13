//! MODULE: src/plan/diff.rs
//! OWNS: Pure GUI-free CLI diff engine comparing current vs. saved `EnginePlan` snapshots.
//! DEPENDS_ON: plan::types::EnginePlan
//! INVARIANTS: Zero `egui` imports; works uniformly across all 8 engines.
//! TESTS: tests/plan_tests.rs

use super::types::EnginePlan;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Unchanged,
    Added,
    Modified,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliDiffResult {
    pub exe_name: String,
    pub env_diffs: Vec<(String, DiffKind)>,
    pub tokens: Vec<(String, DiffKind)>,
    pub removed: Vec<String>,
    pub change_count: usize,
}

/// Computes a flag-aware diff between `current` and `saved` `EnginePlan` values.
pub fn compute_cli_diff(current: &EnginePlan, saved: &EnginePlan) -> CliDiffResult {
    let exe_name = current
        .exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    let saved_envs: HashMap<&str, &str> = saved
        .envs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let cur_env_keys: HashMap<&str, &str> = current
        .envs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();

    let mut env_diffs = Vec::new();
    let mut removed = Vec::new();
    let mut change_count = 0usize;

    for (k, v) in &current.envs {
        let kind = match saved_envs.get(k.as_str()) {
            None => {
                change_count += 1;
                DiffKind::Added
            }
            Some(old) if *old != v.as_str() => {
                change_count += 1;
                DiffKind::Modified
            }
            Some(_) => DiffKind::Unchanged,
        };
        env_diffs.push((format!("{k}={v}"), kind));
    }
    for (k, v) in &saved.envs {
        if !cur_env_keys.contains_key(k.as_str()) {
            change_count += 1;
            removed.push(format!("{k}={v}"));
        }
    }

    let saved_pairs = group_flag_pairs(&saved.args);
    let cur_pairs = group_flag_pairs(&current.args);

    let mut tokens = Vec::with_capacity(current.args.len());
    for (flag, val_opt) in &cur_pairs {
        let kind = match saved_pairs.iter().find(|(sf, _)| sf == flag) {
            None => {
                change_count += 1;
                DiffKind::Added
            }
            Some((_, old_v)) if old_v != val_opt => {
                change_count += 1;
                DiffKind::Modified
            }
            Some(_) => DiffKind::Unchanged,
        };
        tokens.push((flag.clone(), kind));
        if let Some(v) = val_opt {
            tokens.push((v.clone(), kind));
        }
    }

    for (sf, sv) in &saved_pairs {
        if !cur_pairs.iter().any(|(cf, _)| cf == sf) {
            change_count += 1;
            if let Some(v) = sv {
                removed.push(format!("{sf} {v}"));
            } else {
                removed.push(sf.clone());
            }
        }
    }

    CliDiffResult {
        exe_name,
        env_diffs,
        tokens,
        removed,
        change_count,
    }
}

fn group_flag_pairs(args: &[String]) -> Vec<(String, Option<String>)> {
    let mut pairs = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let cur = &args[i];
        if cur.starts_with('-')
            && !cur.contains('=')
            && i + 1 < args.len()
            && !args[i + 1].starts_with('-')
        {
            pairs.push((cur.clone(), Some(args[i + 1].clone())));
            i += 2;
        } else {
            pairs.push((cur.clone(), None));
            i += 1;
        }
    }
    pairs
}