use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_SRC_LINES: usize = 350;
const MAX_DIRECT_DEPS: usize = 5;

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

fn rel_unix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[test]
fn all_src_files_respect_350_line_ceiling() {
    let mut files = Vec::new();
    collect_rs_files(Path::new("src"), &mut files);
    assert!(!files.is_empty(), "src/ must contain Rust modules");

    let mut offenders = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read src file");
        let count = text.lines().count();
        if count > MAX_SRC_LINES {
            offenders.push(format!("{} ({count} lines > {MAX_SRC_LINES})", rel_unix(&file)));
        }
    }
    assert!(
        offenders.is_empty(),
        "Modules exceeded {MAX_SRC_LINES}-line cap:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn all_src_files_have_five_line_machine_header() {
    let mut files = Vec::new();
    collect_rs_files(Path::new("src"), &mut files);

    let required = [
        "//! MODULE:",
        "//! OWNS:",
        "//! DEPENDS_ON:",
        "//! INVARIANTS:",
        "//! TESTS:",
    ];
    let mut missing = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read src file");
        let head: String = text.lines().take(10).collect::<Vec<_>>().join("\n");
        for tag in required {
            if !head.contains(tag) {
                missing.push(format!("{} missing '{tag}'", rel_unix(&file)));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "Missing //! machine headers:\n{}",
        missing.join("\n")
    );
}

#[test]
fn repo_index_matches_src_tree_exactly() {
    let mut disk_files = Vec::new();
    collect_rs_files(Path::new("src"), &mut disk_files);
    let disk_set: BTreeSet<String> = disk_files.iter().map(|p| rel_unix(p)).collect();

    let raw = fs::read_to_string("REPO_INDEX.toml").expect("read REPO_INDEX.toml");
    let parsed: toml::Value = toml::from_str(&raw).expect("parse REPO_INDEX.toml");
    let indexed: BTreeSet<String> = parsed
        .get("files")
        .and_then(toml::Value::as_array)
        .expect("[[files]] array in REPO_INDEX.toml")
        .iter()
        .filter_map(|v| v.get("path").and_then(toml::Value::as_str).map(String::from))
        .collect();

    let missing_in_index: Vec<_> = disk_set.difference(&indexed).cloned().collect();
    let stale_in_index: Vec<_> = indexed.difference(&disk_set).cloned().collect();
    assert!(
        missing_in_index.is_empty() && stale_in_index.is_empty(),
        "REPO_INDEX.toml drift! Missing: {missing_in_index:?} | Stale: {stale_in_index:?}"
    );
}

#[test]
fn cargo_toml_stays_within_five_direct_dependencies() {
    let raw = fs::read_to_string("Cargo.toml").expect("read Cargo.toml");
    let parsed: toml::Value = toml::from_str(&raw).expect("parse Cargo.toml");
    let deps = parsed
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .expect("[dependencies] table");
    assert!(
        deps.len() <= MAX_DIRECT_DEPS,
        "Direct dependencies ({}) exceeded cap of {MAX_DIRECT_DEPS}",
        deps.len()
    );
}

#[test]
fn public_files_contain_no_generic_local_path_or_placeholder_leaks() {
    let mut targets = Vec::new();
    collect_rs_files(Path::new("src"), &mut targets);
    targets.push(PathBuf::from("Cargo.toml"));
    targets.push(PathBuf::from("REPO_INDEX.toml"));
    targets.push(PathBuf::from("AGENTS.md"));

    let forbidden = ["C:\\Users\\", "YOUR_GITHUB_HANDLE", "your-username"];
    let mut hits = Vec::new();
    for file in targets {
        let text = fs::read_to_string(&file).expect("read tracked file");
        for pat in forbidden {
            if text.contains(pat) {
                hits.push(format!("{} contains '{pat}'", rel_unix(&file)));
            }
        }
    }
    assert!(hits.is_empty(), "Leak guard failed:\n{}", hits.join("\n"));
}