//! MODULE: src/gguf/reader.rs
//! OWNS: Fast binary GGUF v2/v3 metadata header reader with O(1) array skipping for large vocabs.
//! DEPENDS_ON: std
//! INVARIANTS: Never panic on truncated, corrupt, or non-GGUF files; cap string/array reads safely.
//! TESTS: tests/schema_gguf_tests.rs

use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

const MAX_KV_ENTRIES: u64 = 2048;
const MAX_ARRAY_LEN: u64 = 2_000_000;
const MAX_TEMPLATE_BYTES: u64 = 65_536;
const MAX_KEY_BYTES: u64 = 512;

/// Parsed metadata extracted from a GGUF file header.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GgufInfo {
    pub file_size_gb: f64,
    pub arch: String,
    pub block_count: u32,
    pub context_length: u32,
    pub expert_count: u32,
    pub embedding_length: u32,
    pub head_count: u32,
    pub head_count_kv: u32,
    pub key_length: u32,
    pub value_length: u32,
    pub sliding_window: u32,
    pub nextn_predict_layers: u32,
    pub has_ssm_metadata: bool,
    pub chat_template: String,
}

/// Probes a GGUF relative to `models_dir`.
pub fn probe_gguf_header(models_dir: &str, rel_path: &str) -> Option<GgufInfo> {
    if rel_path.trim().is_empty() {
        return None;
    }
    let path = if Path::new(rel_path).is_absolute() || models_dir.trim().is_empty() {
        Path::new(rel_path).to_path_buf()
    } else {
        Path::new(models_dir).join(rel_path)
    };
    probe_gguf_file(&path)
}

/// Probes an absolute or relative GGUF file path on disk.
pub fn probe_gguf_file(path: &Path) -> Option<GgufInfo> {
    let meta = std::fs::metadata(path).ok()?;
    let file = File::open(path).ok()?;
    let file_size_gb = meta.len() as f64 / (1024.0 * 1024.0 * 1024.0);
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    parse_gguf_stream(&mut reader, file_size_gb)
}

/// Probes an in-memory GGUF byte slice (used by unit and contract tests).
pub fn probe_gguf_bytes(bytes: &[u8], file_size_gb: f64) -> Option<GgufInfo> {
    let mut cursor = Cursor::new(bytes);
    parse_gguf_stream(&mut cursor, file_size_gb)
}

fn read_u32<R: Read>(r: &mut R) -> Option<u32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf).ok()?;
    Some(u32::from_le_bytes(buf))
}

fn read_i32<R: Read>(r: &mut R) -> Option<i32> {
    let mut buf = [0u8; 4];
    r.read_exact(&mut buf).ok()?;
    Some(i32::from_le_bytes(buf))
}

fn read_u64<R: Read>(r: &mut R) -> Option<u64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf).ok()?;
    Some(u64::from_le_bytes(buf))
}

fn read_i64<R: Read>(r: &mut R) -> Option<i64> {
    let mut buf = [0u8; 8];
    r.read_exact(&mut buf).ok()?;
    Some(i64::from_le_bytes(buf))
}

fn skip_bytes<R: Seek>(r: &mut R, n: u64) -> Option<()> {
    let offset = i64::try_from(n).ok()?;
    r.seek(SeekFrom::Current(offset)).ok()?;
    Some(())
}

fn read_gguf_string<R: Read + Seek>(r: &mut R, max_len: u64) -> Option<String> {
    let len = read_u64(r)?;
    if len <= max_len {
        let mut buf = vec![0u8; len as usize];
        r.read_exact(&mut buf).ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    } else {
        skip_bytes(r, len)?;
        Some(String::new())
    }
}

fn fixed_scalar_size(vtype: u32) -> Option<u64> {
    match vtype {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

fn skip_value<R: Read + Seek>(r: &mut R, vtype: u32, depth: u8) -> Option<()> {
    if depth > 4 {
        return None;
    }
    if let Some(sz) = fixed_scalar_size(vtype) {
        return skip_bytes(r, sz);
    }
    match vtype {
        8 => {
            let len = read_u64(r)?;
            skip_bytes(r, len)
        }
        9 => {
            let elem_type = read_u32(r)?;
            let count = read_u64(r)?;
            if count > MAX_ARRAY_LEN {
                return None;
            }
            if let Some(sz) = fixed_scalar_size(elem_type) {
                let total = count.checked_mul(sz)?;
                skip_bytes(r, total)
            } else {
                for _ in 0..count {
                    skip_value(r, elem_type, depth + 1)?;
                }
                Some(())
            }
        }
        _ => None,
    }
}

fn read_value_as_u32<R: Read + Seek>(r: &mut R, vtype: u32) -> Option<u32> {
    match vtype {
        4 => read_u32(r),
        5 => read_i32(r).map(|v| v.max(0) as u32),
        10 => read_u64(r).map(|v| v.min(u64::from(u32::MAX)) as u32),
        11 => read_i64(r).map(|v| v.clamp(0, i64::from(u32::MAX)) as u32),
        _ => {
            skip_value(r, vtype, 0)?;
            None
        }
    }
}

fn parse_gguf_stream<R: Read + Seek>(r: &mut R, file_size_gb: f64) -> Option<GgufInfo> {
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" {
        return None;
    }
    let version = read_u32(r)?;
    if !(2..=3).contains(&version) {
        return None;
    }
    let _tensor_count = read_u64(r)?;
    let kv_count = read_u64(r)?;

    let mut info = GgufInfo {
        file_size_gb,
        ..GgufInfo::default()
    };

    for _ in 0..kv_count.min(MAX_KV_ENTRIES) {
        let Some(key) = read_gguf_string(r, MAX_KEY_BYTES) else {
            break;
        };
        let Some(vtype) = read_u32(r) else {
            break;
        };

        if key.contains(".ssm.") || key.contains(".deltanet.") {
            info.has_ssm_metadata = true;
        }

        if key == "general.architecture" && vtype == 8 {
            info.arch = read_gguf_string(r, 128).unwrap_or_default();
        } else if key == "tokenizer.chat_template" && vtype == 8 {
            info.chat_template = read_gguf_string(r, MAX_TEMPLATE_BYTES).unwrap_or_default();
        } else if key.ends_with(".block_count") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.block_count = v;
            }
        } else if key.ends_with(".context_length") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.context_length = v;
            }
        } else if key.ends_with(".expert_count") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.expert_count = v;
            }
        } else if key.ends_with(".embedding_length") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.embedding_length = v;
            }
        } else if key.ends_with(".attention.head_count") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.head_count = v;
            }
        } else if key.ends_with(".attention.head_count_kv") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.head_count_kv = v;
            }
        } else if key.ends_with(".attention.key_length") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.key_length = v;
            }
        } else if key.ends_with(".attention.value_length") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.value_length = v;
            }
        } else if key.ends_with(".attention.sliding_window") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.sliding_window = v;
            }
        } else if key.ends_with(".nextn_predict_layers") {
            if let Some(v) = read_value_as_u32(r, vtype) {
                info.nextn_predict_layers = v;
            }
        } else if skip_value(r, vtype, 0).is_none() {
            break;
        }
    }

    Some(info)
}