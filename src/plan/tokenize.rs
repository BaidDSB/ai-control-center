//! MODULE: src/plan/tokenize.rs
//! OWNS: Windows-path-safe CLI tokenizer, shell quoting, preview formatting, and `${PORT}` rewriter.
//! DEPENDS_ON: std
//! INVARIANTS: Backslashes in Windows paths (`C:\Models\a.gguf`) stay literal; `\"` unescapes quotes.
//! TESTS: tests/plan_tests.rs

/// Splits a raw CLI string into tokens, preserving quoted spaces, JSON kwargs, and Windows paths.
pub fn split_quoted_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_double = false;
    let mut in_single = false;
    let mut has_token = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                cur.push(ch);
            }
            i += 1;
            continue;
        }
        if in_double {
            if ch == '\\' && i + 1 < chars.len() && chars[i + 1] == '"' {
                cur.push('"');
                i += 2;
                continue;
            }
            if ch == '"' {
                in_double = false;
            } else {
                cur.push(ch);
            }
            i += 1;
            continue;
        }

        match ch {
            '"' => {
                in_double = true;
                has_token = true;
            }
            '\'' => {
                in_single = true;
                has_token = true;
            }
            c if c.is_whitespace() => {
                if has_token {
                    out.push(std::mem::take(&mut cur));
                    has_token = false;
                }
            }
            c => {
                cur.push(c);
                has_token = true;
            }
        }
        i += 1;
    }

    if has_token {
        out.push(cur);
    }
    out
}

/// Quotes a CLI token when it contains whitespace, quotes, or JSON braces.
pub fn quote_arg(tok: &str) -> String {
    if tok.is_empty() {
        return "\"\"".to_string();
    }
    let needs_quote = tok
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '{' | '}'));
    if !needs_quote {
        return tok.to_string();
    }
    if tok.contains('"') && !tok.contains('\'') {
        format!("'{tok}'")
    } else {
        let escaped = tok.replace('"', "\\\"");
        format!("\"{escaped}\"")
    }
}

/// Formats executable, env vars, and CLI args into a single copyable preview string.
pub fn format_cli_preview(exe_name: &str, args: &[String], envs: &[(String, String)]) -> String {
    let mut parts = Vec::new();
    for (k, v) in envs {
        parts.push(format!("{k}={v}"));
    }
    if !exe_name.trim().is_empty() {
        parts.push(quote_arg(exe_name));
    }
    for a in args {
        parts.push(quote_arg(a));
    }
    parts.join(" ")
}

/// Guarantees that a `llama-swap` command line contains `${PORT}` by rewriting hardcoded ports/addrs.
pub fn ensure_swap_port_in_args(args: &mut Vec<String>, host: &str) {
    if args.is_empty() || args.iter().any(|a| a.contains("${PORT}")) {
        return;
    }
    let clean_host = if host.trim().is_empty() {
        "127.0.0.1"
    } else {
        host.trim()
    };

    let mut i = 0;
    while i < args.len() {
        let tok = args[i].as_str();
        if matches!(tok, "--port" | "-p") && i + 1 < args.len() {
            args[i + 1] = "${PORT}".to_string();
            return;
        }
        if let Some(prefix) = ["--port=", "-p="].iter().find(|p| tok.starts_with(*p)) {
            args[i] = format!("{prefix}${{PORT}}");
            return;
        }
        if matches!(tok, "--addr" | "--listen" | "--bind") && i + 1 < args.len() {
            let h = args[i + 1]
                .rsplit_once(':')
                .map(|(a, _)| a)
                .filter(|a| !a.is_empty())
                .unwrap_or(clean_host);
            args[i + 1] = format!("{h}:${{PORT}}");
            return;
        }
        if let Some(prefix) = ["--addr=", "--listen=", "--bind="]
            .iter()
            .find(|p| tok.starts_with(*p))
        {
            let val = &tok[prefix.len()..];
            let h = val
                .rsplit_once(':')
                .map(|(a, _)| a)
                .filter(|a| !a.is_empty())
                .unwrap_or(clean_host);
            args[i] = format!("{prefix}{h}:${{PORT}}");
            return;
        }
        i += 1;
    }

    if args
        .first()
        .is_some_and(|first| first.eq_ignore_ascii_case("serve"))
    {
        args.push("--addr".to_string());
        args.push(format!("{clean_host}:${{PORT}}"));
    } else {
        args.push("--port".to_string());
        args.push("${PORT}".to_string());
    }
}