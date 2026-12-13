//! MODULE: src/workers/probe.rs
//! OWNS: Worker 3 (`ProbeWorker`) executing async GGUF, directory scan, engine `--help`, and RPC probes.
//! DEPENDS_ON: gguf, runtime::{probe_engine_binary, probe_rpc_reachable}, workers::types
//! INVARIANTS: Keeps all disk I/O and subprocess probing off the 60 FPS egui render thread.
//! TESTS: tests/workers_lan_tests.rs

use super::types::{ProbeCmd, ProbeEvent, WakeFn};
use crate::gguf::{
    ModelCapabilities, detect_capabilities, probe_gguf_header, scan_models_for_extensions,
};
use crate::runtime::{probe_engine_binary, probe_rpc_reachable};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Single background `mpsc` worker handling all on-demand filesystem and CLI probes.
pub struct ProbeWorker {
    cmd_tx: Sender<ProbeCmd>,
    evt_rx: Receiver<ProbeEvent>,
    handle: Option<JoinHandle<()>>,
}

impl ProbeWorker {
    pub fn spawn(wake: Option<WakeFn>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<ProbeCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<ProbeEvent>();

        let handle = thread::spawn(move || {
            while let Ok(cmd) = cmd_rx.recv() {
                let evt = match cmd {
                    ProbeCmd::Shutdown => break,
                    ProbeCmd::ProbeGguf {
                        key,
                        models_dir,
                        rel_path,
                    } => {
                        let info = probe_gguf_header(&models_dir, &rel_path);
                        let caps = info
                            .as_ref()
                            .map(detect_capabilities)
                            .unwrap_or_else(ModelCapabilities::unknown);
                        ProbeEvent::GgufProbed { key, info, caps }
                    }
                    ProbeCmd::ScanModels { tag, dir, exts } => {
                        let ext_refs: Vec<&str> = exts.iter().map(String::as_str).collect();
                        let files = scan_models_for_extensions(&dir, &ext_refs);
                        ProbeEvent::ModelsScanned { tag, files }
                    }
                    ProbeCmd::ProbeEngine {
                        family_id,
                        version_id,
                        exe_path,
                    } => ProbeEvent::EngineProbed {
                        family_id,
                        version_id,
                        result: probe_engine_binary(&exe_path),
                    },
                    ProbeCmd::ProbeRpcOnce { endpoint } => {
                        let online = probe_rpc_reachable(&endpoint);
                        ProbeEvent::RpcReachable { endpoint, online }
                    }
                };

                if evt_tx.send(evt).is_err() {
                    break;
                }
                if let Some(cb) = &wake {
                    cb();
                }
            }
        });

        Self {
            cmd_tx,
            evt_rx,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: ProbeCmd) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<ProbeEvent> {
        let mut out = Vec::new();
        while let Ok(evt) = self.evt_rx.try_recv() {
            out.push(evt);
        }
        out
    }

    pub fn recv_timeout(&self, dur: Duration) -> Option<ProbeEvent> {
        self.evt_rx.recv_timeout(dur).ok()
    }
}

impl Drop for ProbeWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(ProbeCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}