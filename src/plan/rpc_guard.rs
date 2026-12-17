//! MODULE: src/plan/rpc_guard.rs
//! OWNS: Launch-time RPC endpoint rewriting and smart offline multi-GPU flag stripping.
//! DEPENDS_ON: std
//! INVARIANTS: Strips `-dev` only when targeting RPC or comma-separated multi-device splits; preserves single local `-dev`.
//! TESTS: tests/plan_tests.rs

fn is_rpc_or_multi_device(val: &str) -> bool {
    let lower = val.trim().to_ascii_lowercase();
    lower.contains("rpc") || lower.contains(',')
}

/// Strips `--rpc`, `-ts`/`--tensor-split`, `-mg`/`--main-gpu`, and RPC/multi-device `-dev`/`--device`
/// during offline `Auto` RPC fallback so a single profile runs cleanly both online and locally.
pub fn strip_offline_rpc_and_multi_gpu_flags(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;

    while i < args.len() {
        let tok = args[i].as_str();

        // Two-token flags always stripped when RPC falls back offline
        if matches!(
            tok,
            "--rpc" | "-ts" | "--tensor-split" | "-mg" | "--main-gpu"
        ) {
            i += if i + 1 < args.len() { 2 } else { 1 };
            continue;
        }

        // Single-token `=` forms always stripped
        if [
            "--rpc=",
            "-ts=",
            "--tensor-split=",
            "-mg=",
            "--main-gpu=",
        ]
        .iter()
        .any(|p| tok.starts_with(p))
        {
            i += 1;
            continue;
        }

        // `-dev` / `--device`: strip ONLY if targeting RPC or multi-device comma list
        if matches!(tok, "-dev" | "--device") && i + 1 < args.len() {
            if is_rpc_or_multi_device(&args[i + 1]) {
                i += 2;
                continue;
            }
            out.push(args[i].clone());
            out.push(args[i + 1].clone());
            i += 2;
            continue;
        }
        if let Some(val) = tok
            .strip_prefix("-dev=")
            .or_else(|| tok.strip_prefix("--device="))
            && is_rpc_or_multi_device(val)
        {
            i += 1;
            continue;
        }

        out.push(args[i].clone());
        i += 1;
    }

    out
}

/// Rewrites an existing `--rpc` flag to `endpoint`, or appends `--rpc <endpoint>` if absent.
pub fn rewrite_rpc_endpoint_in_args(args: &[String], endpoint: &str) -> Vec<String> {
    let ep = endpoint.trim();
    if ep.is_empty() {
        return args.to_vec();
    }
    let mut out = Vec::with_capacity(args.len() + 2);
    let mut replaced = false;
    let mut i = 0;

    while i < args.len() {
        let tok = args[i].as_str();
        if tok == "--rpc" {
            out.push("--rpc".to_string());
            out.push(ep.to_string());
            replaced = true;
            i += if i + 1 < args.len() { 2 } else { 1 };
            continue;
        }
        if tok.starts_with("--rpc=") {
            out.push(format!("--rpc={ep}"));
            replaced = true;
            i += 1;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }

    if !replaced {
        out.push("--rpc".to_string());
        out.push(ep.to_string());
    }
    out
}