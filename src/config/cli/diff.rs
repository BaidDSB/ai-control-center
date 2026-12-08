use crate::config::schema::{ModelDirs, ModelProfile};
use std::collections::HashMap;

pub(super) fn parse_cli_pairs(tokens: &[String]) -> (Vec<(String, String)>, HashMap<String, String>) {
    let mut ordered = Vec::new();
    let mut map = HashMap::new();
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok.starts_with('-') {
            if i + 1 < tokens.len() && !tokens[i + 1].starts_with('-') {
                let val = tokens[i + 1].clone();
                ordered.push((tok.clone(), val.clone()));
                map.insert(tok.clone(), val);
                i += 2;
            } else {
                ordered.push((tok.clone(), String::new()));
                map.insert(tok.clone(), String::new());
                i += 1;
            }
        } else {
            ordered.push((tok.clone(), String::new()));
            i += 1;
        }
    }
    (ordered, map)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    Unchanged,
    Added,
    Modified,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliDiff {
    pub exe_name: String,
    pub env_pinned: Option<DiffKind>,
    pub tokens: Vec<(String, DiffKind)>,
    pub removed: Vec<String>,
    pub change_count: usize,
}

pub fn compute_cli_diff(current: &ModelProfile, saved: &ModelProfile, models_dir: &str) -> CliDiff {
    compute_cli_diff_with_rpc(
        current,
        saved,
        models_dir,
        current.single.legacy_rpc_opt(),
        saved.single.legacy_rpc_opt(),
    )
}

pub fn compute_cli_diff_with_rpc(
    current: &ModelProfile,
    saved: &ModelProfile,
    models_dir: &str,
    cur_rpc: Option<&str>,
    sav_rpc: Option<&str>,
) -> CliDiff {
    let dirs = ModelDirs::from_models_only(models_dir);
    compute_cli_diff_with_dirs(current, saved, dirs, dirs, cur_rpc, sav_rpc)
}

pub fn compute_cli_diff_with_dirs(
    current: &ModelProfile,
    saved: &ModelProfile,
    cur_dirs: ModelDirs<'_>,
    sav_dirs: ModelDirs<'_>,
    cur_rpc: Option<&str>,
    sav_rpc: Option<&str>,
) -> CliDiff {
    let mut removed = Vec::new();
    let mut change_count = 0usize;

    let env_pinned = if current.should_disable_cuda_pinned() {
        if !saved.should_disable_cuda_pinned() {
            change_count += 1;
            Some(DiffKind::Added)
        } else {
            Some(DiffKind::Modified)
        }
    } else {
        if saved.should_disable_cuda_pinned() {
            removed.push("GGML_CUDA_NO_PINNED=1".to_string());
            change_count += 1;
        }
        None
    };

    if current.engine_dir_override != saved.engine_dir_override
        || current.engine_kind != saved.engine_kind
        || current.engine_exe_override != saved.engine_exe_override
        || current.use_manual_flags != saved.use_manual_flags
        || current.use_advanced_flags != saved.use_advanced_flags
    {
        change_count += 1;
    }

    let cur_args = current.build_llama_args_with_dirs(cur_dirs, cur_rpc);
    let sav_args = saved.build_llama_args_with_dirs(sav_dirs, sav_rpc);
    let (cur_pairs, cur_map) = parse_cli_pairs(&cur_args);
    let (sav_pairs, sav_map) = parse_cli_pairs(&sav_args);

    let mut tokens = Vec::with_capacity(cur_pairs.len());
    for (k, v) in &cur_pairs {
        let pair_str = if v.is_empty() { k.clone() } else { format!("{k} {v}") };
        match sav_map.get(k) {
            None => {
                tokens.push((pair_str, DiffKind::Added));
                change_count += 1;
            }
            Some(old_v) if old_v != v => {
                tokens.push((pair_str, DiffKind::Modified));
                change_count += 1;
            }
            Some(_) => {
                tokens.push((pair_str, DiffKind::Unchanged));
            }
        }
    }

    for (k, v) in &sav_pairs {
        if !cur_map.contains_key(k) {
            let pair_str = if v.is_empty() { k.clone() } else { format!("{k} {v}") };
            removed.push(pair_str);
            change_count += 1;
        }
    }

    CliDiff {
        exe_name: current.effective_engine_exe().to_string(),
        env_pinned,
        tokens,
        removed,
        change_count,
    }
}

