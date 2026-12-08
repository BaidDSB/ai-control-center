use std::path::Path;

pub fn split_cli_tokens(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(&next) = chars.peek() {
                        if next == '"' || next == '\\' {
                            cur.push(chars.next().unwrap());
                        } else {
                            cur.push(ch);
                        }
                    } else {
                        cur.push(ch);
                    }
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(ch);
                }
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn resolve_aux_gguf_path(
    primary_dir: &str,
    fallback_dir: &str,
    rel_or_abs: &str,
) -> std::path::PathBuf {
    let trimmed = rel_or_abs.trim();
    let p = Path::new(trimmed);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let base = if !primary_dir.trim().is_empty() {
        primary_dir.trim()
    } else {
        fallback_dir.trim()
    };
    if base.is_empty() {
        p.to_path_buf()
    } else {
        Path::new(base).join(trimmed)
    }
}

pub(super) fn strip_aux_prefix(raw: &str, primary_dir: &str, fallback_dir: &str) -> String {
    let trimmed = raw.trim();
    for prefix in [
        "__MODELS__\\",
        "__MODELS__/",
        "__MMPROJ__\\",
        "__MMPROJ__/",
        "__MTP__\\",
        "__MTP__/",
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    for dir in [primary_dir, fallback_dir] {
        let d = dir.trim().trim_end_matches(['\\', '/']);
        if !d.is_empty() && trimmed.len() > d.len() && trimmed.is_char_boundary(d.len()) {
            let matches_dir = if cfg!(windows) {
                trimmed[..d.len()].eq_ignore_ascii_case(d)
            } else {
                &trimmed[..d.len()] == d
            };
            if matches_dir {
                let after = &trimmed[d.len()..];
                if after.starts_with('\\') || after.starts_with('/') {
                    let rest = after.trim_start_matches(['\\', '/']);
                    if !rest.is_empty() {
                        return rest.to_string();
                    }
                }
            }
        }
    }
    trimmed.to_string()
}

pub(super) fn strip_model_prefix(raw: &str, models_dir: &str) -> String {
    strip_aux_prefix(raw, models_dir, models_dir)
}

