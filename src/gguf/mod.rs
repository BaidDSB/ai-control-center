//! MODULE: src/gguf/mod.rs
//! OWNS: GGUF header probing, deep model capability detection, VRAM estimation, and file scanning.
//! DEPENDS_ON: gguf::{reader, capabilities, vram_estimator, scanner}, schema::CapReq
//! INVARIANTS: Never invoke probe/scan functions directly inside the 60 FPS egui render loop.
//! TESTS: tests/schema_gguf_tests.rs

mod capabilities;
mod reader;
mod scanner;
mod vram_estimator;

pub use capabilities::{ModelCapabilities, ReasoningKind, detect_capabilities};
pub use reader::{GgufInfo, probe_gguf_bytes, probe_gguf_file, probe_gguf_header};
pub use scanner::{scan_gguf_models, scan_models_for_extensions};
pub use vram_estimator::{VramEstimate, VramInput, estimate_vram};