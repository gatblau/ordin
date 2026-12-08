//! C12 — SandboxRuntime (the isolation boundary, ADR-013/019). Runs the RustPython
//! guest (`wasm32-wasip1`) on a hardened Wasmtime engine with **no ambient authority**:
//! exactly **one capability host import** (the broker call shim) plus a **deny-by-default
//! WASI subset** — monotonic clock, randomness, and captured stdin/stdout/stderr only;
//! no filesystem except the run's own working folder when it has one (`/work`, C19,
//! ADR-041), no sockets, no environment, no args. The guest artefact
//! digest is verified before instantiation (ADR-018, fail-closed). Resource limits
//! (fuel, epoch deadline, max memory) terminate a run as `RUNTIME_LIMIT`.
//!
//! The agent Python `code` is delivered to the guest on **stdin**; `print(...)` is
//! captured from **stdout/stderr**. The guest reaches the broker only via `broker_call`.

use crate::broker::BrokerCall;
use crate::types::{CallSummary, RunResult, UntrustedMcpResult, UntrustedPart};
use crate::workdir::{WorkDir, GUEST_MOUNT};
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use wasmtime::{
    Caller, Config, Engine, Linker, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, Trap,
    UpdateDeadline,
};
use wasmtime_wasi::p1::WasiP1Ctx;
use wasmtime_wasi::p2::pipe::{MemoryInputPipe, MemoryOutputPipe};
use wasmtime_wasi::{FsPerms, I32Exit, WasiCtxBuilder};

/// Exit code stamped on a `RunResult` when the run was terminated by a resource limit
/// (fuel / epoch / memory) or a guest trap. The Controller maps this to `RUNTIME_LIMIT`.
pub const RUNTIME_LIMIT_EXIT: i32 = -2;
/// How often the working-folder watcher measures the folder during a run (ADR-041).
const WORK_WATCH_INTERVAL: Duration = Duration::from_millis(50);

/// Exit code when the guest could not be instantiated or lacks the `_start` entry.
pub const RUNTIME_INSTANTIATE_EXIT: i32 = -3;

/// Per-run resource limits (ADR-019).
#[derive(Debug, Clone)]
pub struct Limits {
    pub fuel: Option<u64>,
    pub epoch_deadline: Duration,
    pub max_memory_bytes: usize,
    pub max_output_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            fuel: Some(2_000_000_000),
            epoch_deadline: Duration::from_secs(30),
            max_memory_bytes: 512 * 1024 * 1024,
            max_output_bytes: 1024 * 1024,
        }
    }
}

/// The per-run set of `{api_name → capId}` mappings the guest may invoke.
#[derive(Debug, Clone, Default)]
pub struct CapabilityBundle {
    pub mappings: HashMap<String, [u8; 16]>,
}

/// Startup failure of the runtime (fail-closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    /// The bundled guest digest does not match `PYS_GUEST_ARTIFACT_DIGEST`.
    ArtifactMismatch,
    /// The guest module could not be compiled.
    GuestInvalid,
}

impl RuntimeError {
    pub fn code(&self) -> &'static str {
        match self {
            RuntimeError::ArtifactMismatch => "RUNTIME_ARTIFACT_MISMATCH",
            RuntimeError::GuestInvalid => "RUNTIME_ARTIFACT_MISMATCH",
        }
    }
}

/// Mutable per-run store state: the deny-by-default WASI ctx, resource limiter, the
/// capability bundle, the collected per-call summaries, and host-side diagnostics
/// (broker-error codes) accumulated by the broker shim for surfacing on stderr.
struct StoreData {
    wasi: WasiP1Ctx,
    limits: StoreLimits,
    bundle: HashMap<String, [u8; 16]>,
    calls: Vec<CallSummary>,
    /// Broker-error codes appended by the `broker_call` shim. Merged into the run's
    /// stderr so a failed brokered call is no longer indistinguishable from one that
    /// returned an empty body.
    host_stderr: String,
}

pub struct SandboxRuntime {
    engine: Engine,
    module: Module,
    broker: Arc<dyn BrokerCall>,
}

impl SandboxRuntime {
    /// Build the runtime: verify the guest digest (fail-closed), then compile the guest
    /// on a hardened engine. `guest` may be a wasm binary or (with the `wat` feature) WAT.
    pub fn new(
        expected_digest_hex: &str,
        guest: &[u8],
        broker: Arc<dyn BrokerCall>,
    ) -> Result<SandboxRuntime, RuntimeError> {
        if sha256_hex(guest) != expected_digest_hex.trim().to_ascii_lowercase() {
            return Err(RuntimeError::ArtifactMismatch);
        }
        let engine = Engine::new(&hardened_config()).map_err(|_| RuntimeError::GuestInvalid)?;
        let module = Module::new(&engine, guest).map_err(|_| RuntimeError::GuestInvalid)?;
        Ok(SandboxRuntime {
            engine,
            module,
            broker,
        })
    }

    /// The digest the runtime will accept for a guest (so callers can pin it).
    pub fn digest_of(guest: &[u8]) -> String {
        sha256_hex(guest)
    }

    /// Run the guest: deliver `code` on stdin, capture stdout/stderr, surface the
    /// broker capability via the single host import. Resource exhaustion or a guest
    /// trap terminates the run with `RUNTIME_LIMIT_EXIT`.
    pub async fn run(&self, code: &str, bundle: &CapabilityBundle, limits: &Limits) -> RunResult {
        self.run_in(code, bundle, limits, None).await
    }

    /// As `run`, with an optional per-run working folder (C19, ADR-041) preopened in the
    /// guest at `/work` — the guest's only directory. While the run lasts, a watcher stops
    /// it as `RUNTIME_LIMIT` if the folder grows past its total-bytes bound.
    pub async fn run_in(
        &self,
        code: &str,
        bundle: &CapabilityBundle,
        limits: &Limits,
        work: Option<&WorkDir>,
    ) -> RunResult {
        let stdout = MemoryOutputPipe::new(limits.max_output_bytes.max(4096));
        let stderr = MemoryOutputPipe::new(64 * 1024);
        let mut builder = WasiCtxBuilder::new();
        builder
            .stdin(MemoryInputPipe::new(code.as_bytes().to_vec()))
            .stdout(stdout.clone())
            .stderr(stderr.clone());
        // No args, no env, no sockets — deny-by-default (ADR-019). The only preopen is the
        // run's own working folder, when the run has one (ADR-041).
        if let Some(work) = work {
            if builder
                .preopened_dir(work.host_path(), GUEST_MOUNT, FsPerms::ReadWrite)
                .is_err()
            {
                return fail(RUNTIME_INSTANTIATE_EXIT, String::new());
            }
        }
        let wasi = builder.build_p1();

        let data = StoreData {
            wasi,
            limits: StoreLimitsBuilder::new()
                .memory_size(limits.max_memory_bytes)
                .build(),
            bundle: bundle.mappings.clone(),
            calls: Vec::new(),
            host_stderr: String::new(),
        };
        let mut store = Store::new(&self.engine, data);
        store.limiter(|d| &mut d.limits);
        if let Some(fuel) = limits.fuel {
            let _ = store.set_fuel(fuel);
        }
        // Per-run stop (OQ-WD-1): the engine epoch is shared by every run, so a tick only
        // asks each store's callback whether *its own* run must stop. Only this run's
        // deadline ticker or folder watcher sets `stop`; any other run's tick continues.
        let stop = Arc::new(AtomicBool::new(false));
        store.set_epoch_deadline(1);
        {
            let stop = stop.clone();
            store.epoch_deadline_callback(move |_| {
                Ok(if stop.load(Ordering::SeqCst) {
                    UpdateDeadline::Interrupt
                } else {
                    UpdateDeadline::Continue(1)
                })
            });
        }

        let mut linker: Linker<StoreData> = Linker::new(&self.engine);
        // The hardened WASI subset + the single broker capability import.
        if wasmtime_wasi::p1::add_to_linker_async(&mut linker, |d: &mut StoreData| &mut d.wasi)
            .is_err()
            || self.link_broker_shim(&mut linker).is_err()
        {
            return fail(RUNTIME_INSTANTIATE_EXIT, String::new());
        }

        // Background deadline ticker: after the deadline, mark this run stopped and bump the
        // engine epoch so its store's callback traps it (→ RUNTIME_LIMIT).
        let engine = self.engine.clone();
        let deadline = limits.epoch_deadline;
        let ticker_stop = stop.clone();
        let ticker = tokio::spawn(async move {
            tokio::time::sleep(deadline).await;
            ticker_stop.store(true, Ordering::SeqCst);
            engine.increment_epoch();
        });
        // Working-folder watcher (ADR-041): a guest writing past the folder's total-bytes
        // bound is stopped the same way as a deadline overrun.
        let watcher = work.map(|w| {
            let engine = self.engine.clone();
            let root = w.host_path().to_path_buf();
            let max = w.limits().max_total_bytes;
            let watch_stop = stop.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(WORK_WATCH_INTERVAL).await;
                    if crate::workdir::dir_bytes(&root) > max {
                        watch_stop.store(true, Ordering::SeqCst);
                        engine.increment_epoch();
                        return;
                    }
                }
            })
        });

        let call_result = match linker.instantiate_async(&mut store, &self.module).await {
            Ok(instance) => match instance.get_typed_func::<(), ()>(&mut store, "_start") {
                Ok(start) => Some(start.call_async(&mut store, ()).await),
                Err(_) => None, // no `_start` — not a WASI command
            },
            // Running out of fuel while the module starts is a resource limit, not a bad guest.
            Err(e) if matches!(e.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)) => Some(Err(e)),
            Err(_) => None, // instantiation failed (e.g. an unsatisfied import)
        };
        ticker.abort();
        if let Some(w) = watcher {
            w.abort();
        }

        // A WASI command signals normal exit by trapping with `I32Exit`; a real trap
        // (fuel/epoch/memory) maps to RUNTIME_LIMIT.
        let exit_code = match &call_result {
            None => RUNTIME_INSTANTIATE_EXIT,
            Some(Ok(())) => 0,
            Some(Err(e)) => match e.downcast_ref::<I32Exit>() {
                Some(exit) => exit.0,
                None => RUNTIME_LIMIT_EXIT,
            },
        };

        let data = store.into_data();
        let calls = data.calls;
        let host_stderr = data.host_stderr;
        let raw = stdout.contents();
        let truncated = raw.len() > limits.max_output_bytes;
        let take = raw.len().min(limits.max_output_bytes);
        let stdout_s = String::from_utf8_lossy(&raw[..take]).into_owned();
        let stderr_s = if exit_code == RUNTIME_LIMIT_EXIT {
            // A resource-limit kill owns stderr wholesale (the Controller matches this
            // sentinel); host diagnostics are immaterial to that outcome.
            "RUNTIME_LIMIT".to_string()
        } else {
            let mut s = String::from_utf8_lossy(&stderr.contents()).into_owned();
            if !host_stderr.is_empty() {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push('\n');
                }
                s.push_str(&host_stderr);
            }
            s
        };

        RunResult {
            stdout: stdout_s,
            stderr: stderr_s,
            exit_code,
            api_calls: calls,
            truncated,
            changes: None,
        }
    }

    /// Link exactly one **capability** host import: `env.broker_call`, carrying a **tagged**
    /// request (ADR-034). `kind=0` is a REST call (`a`=verb, `b`=path) routed to
    /// `IdentityBroker.call`; `kind=1` is an MCP `tools/call` (`a`=tool, `b`=arguments JSON)
    /// routed to `IdentityBroker.call_tool`. The tag is carried inside the single import, so
    /// this remains **one** capability host import (the ADR-013/019 isolation invariant). The
    /// shim reads the strings from guest memory, maps `api → capId` via the bundle, forwards
    /// to the broker, and writes the sanitised result back. A token is never written back.
    fn link_broker_shim(&self, linker: &mut Linker<StoreData>) -> wasmtime::Result<()> {
        let broker = self.broker.clone();
        linker.func_wrap_async(
            "env",
            "broker_call",
            move |mut caller: Caller<'_, StoreData>,
                  (kind, api_ptr, api_len, a_ptr, a_len, b_ptr, b_len, out_ptr, out_cap): (
                i32,
                i32,
                i32,
                i32,
                i32,
                i32,
                i32,
                i32,
                i32,
            )| {
                let broker = broker.clone();
                Box::new(async move {
                    let mem = match caller.get_export("memory").and_then(|e| e.into_memory()) {
                        Some(m) => m,
                        None => return -1i32,
                    };
                    let api = match read_str(&mem, &caller, api_ptr, api_len) {
                        Some(s) => s,
                        None => return -1,
                    };
                    // a = verb (rest) / tool (mcp); b = path (rest) / arguments JSON (mcp).
                    let a = match read_str(&mem, &caller, a_ptr, a_len) {
                        Some(s) => s,
                        None => return -1,
                    };
                    let b = match read_str(&mem, &caller, b_ptr, b_len) {
                        Some(s) => s,
                        None => return -1,
                    };
                    let cap_id = match caller.data().bundle.get(&api).copied() {
                        Some(id) => id,
                        None => return -1, // unknown api name → guest-visible error
                    };

                    match kind {
                        // REST call (C10/C11).
                        0 => {
                            let no_params = Vec::new();
                            match broker.call_boxed(&cap_id, &a, &b, &no_params, &[]).await {
                                Ok(resp) => {
                                    let n = resp.body.len().min(out_cap.max(0) as usize);
                                    if mem
                                        .write(&mut caller, out_ptr as usize, &resp.body[..n])
                                        .is_err()
                                    {
                                        return -1;
                                    }
                                    caller.data_mut().calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: b,
                                        method: a,
                                        status: Some(resp.status),
                                    });
                                    n as i32
                                }
                                Err(e) => {
                                    let diag = format!("broker_call {a} {b}: {}\n", e.code());
                                    let data = caller.data_mut();
                                    data.host_stderr.push_str(&diag);
                                    data.calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: b,
                                        method: a,
                                        status: None,
                                    });
                                    -1
                                }
                            }
                        }
                        // MCP tools/call (C17/C11, ADR-034).
                        1 => {
                            let arguments: Value = if b.trim().is_empty() {
                                json!({})
                            } else {
                                match serde_json::from_str(&b) {
                                    Ok(v) => v,
                                    Err(_) => return -1, // malformed guest arguments
                                }
                            };
                            match broker.call_tool_boxed(&cap_id, &a, &arguments).await {
                                Ok(result) => {
                                    let body = mcp_result_to_json(&result);
                                    let n = body.len().min(out_cap.max(0) as usize);
                                    if mem
                                        .write(&mut caller, out_ptr as usize, &body[..n])
                                        .is_err()
                                    {
                                        return -1;
                                    }
                                    caller.data_mut().calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: a,
                                        method: "mcp.tools/call".to_string(),
                                        status: Some(200),
                                    });
                                    n as i32
                                }
                                Err(e) => {
                                    let diag = format!("broker_call mcp {a}: {}\n", e.code());
                                    let data = caller.data_mut();
                                    data.host_stderr.push_str(&diag);
                                    data.calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: a,
                                        method: "mcp.tools/call".to_string(),
                                        status: None,
                                    });
                                    -1
                                }
                            }
                        }
                        // REST with a request envelope (`curl`, ADR-044): `a`=verb, `b`=request
                        // JSON `{path, query, headers, bodyBase64}`; the result is the response
                        // envelope `{untrusted, status, contentType, truncated, bodyBase64}`.
                        // spec: shell-guest/phase-3-components#SG-C12-2
                        2 => {
                            let req = match parse_envelope(&b) {
                                Some(r) => r,
                                None => {
                                    caller
                                        .data_mut()
                                        .host_stderr
                                        .push_str(&format!("broker_call {a} : VAL_ERR\n"));
                                    return -1;
                                }
                            };
                            match broker
                                .call_enveloped_boxed(
                                    &cap_id,
                                    &a,
                                    &req.path,
                                    &req.query,
                                    &req.headers,
                                    &req.body,
                                )
                                .await
                            {
                                Ok(resp) => {
                                    let env = response_envelope(&resp);
                                    let n = env.len().min(out_cap.max(0) as usize);
                                    if mem.write(&mut caller, out_ptr as usize, &env[..n]).is_err()
                                    {
                                        return -1;
                                    }
                                    caller.data_mut().calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: req.path,
                                        method: a,
                                        status: Some(resp.status),
                                    });
                                    n as i32
                                }
                                Err(e) => {
                                    let diag =
                                        format!("broker_call {a} {}: {}\n", req.path, e.code());
                                    let data = caller.data_mut();
                                    data.host_stderr.push_str(&diag);
                                    data.calls.push(CallSummary {
                                        provider: String::new(),
                                        host: String::new(),
                                        path: req.path,
                                        method: a,
                                        status: None,
                                    });
                                    -1
                                }
                            }
                        }
                        _ => -1, // unknown tag
                    }
                })
            },
        )?;
        Ok(())
    }
}

/// Serialise an `UntrustedMcpResult` to the JSON the guest SDK parses (ADR-034). Binary
/// parts (image / embedded resource) are base64-encoded under `data_b64`; a text part's
/// body is decoded lossily; a `structuredContent` part is embedded as JSON; a resource
/// link carries a uri only. The `untrusted` marker is always present.
fn mcp_result_to_json(r: &UntrustedMcpResult) -> Vec<u8> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let parts: Vec<Value> = r
        .parts
        .iter()
        .map(|p| match p {
            UntrustedPart::Text { content_type, body } => json!({
                "type": "text",
                "content_type": content_type,
                "text": String::from_utf8_lossy(body),
            }),
            UntrustedPart::Json { body } => json!({
                "type": "json",
                "json": serde_json::from_slice::<Value>(body).unwrap_or(Value::Null),
            }),
            UntrustedPart::Image { mime_type, body } => json!({
                "type": "image",
                "mime_type": mime_type,
                "data_b64": b64.encode(body),
            }),
            UntrustedPart::ResourceLink { uri, mime_type } => json!({
                "type": "resource_link",
                "uri": uri,
                "mime_type": mime_type,
            }),
            UntrustedPart::EmbeddedResource {
                uri,
                mime_type,
                body,
            } => json!({
                "type": "embedded_resource",
                "uri": uri,
                "mime_type": mime_type,
                "data_b64": b64.encode(body),
            }),
        })
        .collect();
    let v = json!({
        "untrusted": r.untrusted,
        "is_error": r.is_error,
        "truncated": r.truncated,
        "parts": parts,
    });
    serde_json::to_vec(&v).unwrap_or_default()
}

/// A tag-2 request from the guest (SG-G4-3).
struct Envelope {
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn pairs(v: Option<&Value>) -> Option<Vec<(String, String)>> {
    let mut out = Vec::new();
    for p in v.map(|v| v.as_array()).unwrap_or(Some(&Vec::new()))? {
        let p = p.as_array()?;
        out.push((
            p.first()?.as_str()?.to_string(),
            p.get(1)?.as_str()?.to_string(),
        ));
    }
    Some(out)
}

fn parse_envelope(b: &str) -> Option<Envelope> {
    let v: Value = serde_json::from_str(b).ok()?;
    let body = match v.get("bodyBase64").and_then(|x| x.as_str()) {
        Some(s) => base64::engine::general_purpose::STANDARD.decode(s).ok()?,
        None => Vec::new(),
    };
    Some(Envelope {
        path: v.get("path")?.as_str()?.to_string(),
        query: pairs(v.get("query"))?,
        headers: pairs(v.get("headers"))?,
        body,
    })
}

/// The tag-2 response: the sanitised untrusted envelope (ADR-017), body base64-encoded.
fn response_envelope(r: &crate::types::UntrustedResponse) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "untrusted": r.untrusted,
        "status": r.status,
        "contentType": r.content_type,
        "truncated": r.truncated,
        "bodyBase64": base64::engine::general_purpose::STANDARD.encode(&r.body),
    }))
    .unwrap_or_default()
}

fn fail(code: i32, stderr: String) -> RunResult {
    RunResult {
        stdout: String::new(),
        stderr,
        exit_code: code,
        api_calls: Vec::new(),
        truncated: false,
        changes: None,
    }
}

/// The hardened engine config (ADR-019): fuel + epoch interruption for resource limits,
/// risky proposals disabled. The WASI subset is provided via the linker, not here.
fn hardened_config() -> Config {
    let mut config = Config::new();
    config.consume_fuel(true);
    config.epoch_interruption(true);
    // RustPython's frozen-stdlib import recurses deeply; give the guest a generous
    // wasm stack (and a larger async fiber stack, which must exceed it) so init does
    // not overflow. Still bounded — not unlimited recursion.
    config.max_wasm_stack(8 * 1024 * 1024);
    config.async_stack_size(16 * 1024 * 1024);
    // Threads are the one proposal we hard-deny (shared memory / atomics are not part
    // of the single-threaded guest contract). Other proposals are left at Wasmtime's
    // defaults because the RustPython `wasm32-wasip1` artefact is built with the
    // standard rustc feature set (reference-types, bulk-memory, multivalue, sign-ext);
    // disabling those would fail module validation. Tightening to an explicit
    // guest-matched allow-list is tracked as FU-020.
    config.wasm_threads(false);
    config
}

fn read_str(mem: &Memory, store: &Caller<'_, StoreData>, ptr: i32, len: i32) -> Option<String> {
    if ptr < 0 || len < 0 {
        return None;
    }
    let (ptr, len) = (ptr as usize, len as usize);
    let data = mem.data(store);
    let slice = data.get(ptr..ptr.checked_add(len)?)?;
    std::str::from_utf8(slice).ok().map(|s| s.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: shell-guest/phase-3-components#SG-C12-2
    #[test]
    fn envelope_is_validated() {
        let ok = parse_envelope(
            r#"{"path":"/v1","query":[["a","b"]],"headers":[["Accept","x"]],"bodyBase64":"aGk="}"#,
        )
        .unwrap();
        assert_eq!(
            (ok.path.as_str(), ok.body.as_slice()),
            ("/v1", b"hi".as_slice())
        );
        assert_eq!(ok.query, vec![("a".to_string(), "b".to_string())]);
        assert!(parse_envelope("not json").is_none());
        assert!(
            parse_envelope(r#"{"query":[]}"#).is_none(),
            "path is required"
        );
        assert!(
            parse_envelope(r#"{"path":"/","bodyBase64":"%%%"}"#).is_none(),
            "bad base64"
        );
        assert!(parse_envelope(r#"{"path":"/","headers":[["only-one"]]}"#).is_none());
        let env: Value =
            serde_json::from_slice(&response_envelope(&crate::types::UntrustedResponse {
                untrusted: true,
                status: 201,
                content_type: "text/plain".into(),
                body: b"ok".to_vec(),
                truncated: false,
            }))
            .unwrap();
        assert_eq!(
            env,
            json!({"untrusted": true, "status": 201, "contentType": "text/plain", "truncated": false, "bodyBase64": "b2s="})
        );
    }

    #[test]
    fn mcp_result_json_shape() {
        let result = UntrustedMcpResult {
            untrusted: true,
            is_error: false,
            truncated: true,
            parts: vec![
                UntrustedPart::Text {
                    content_type: "text/plain".into(),
                    body: b"hello".to_vec(),
                },
                UntrustedPart::ResourceLink {
                    uri: "file:///x".into(),
                    mime_type: None,
                },
                UntrustedPart::Image {
                    mime_type: "image/png".into(),
                    body: b"hi".to_vec(),
                },
            ],
        };
        let v: Value = serde_json::from_slice(&mcp_result_to_json(&result)).unwrap();
        assert_eq!(v["untrusted"], json!(true));
        assert_eq!(v["is_error"], json!(false));
        assert_eq!(v["truncated"], json!(true));
        let parts = v["parts"].as_array().unwrap();
        assert_eq!(parts[0]["type"], json!("text"));
        assert_eq!(parts[0]["text"], json!("hello"));
        assert_eq!(parts[1]["type"], json!("resource_link"));
        assert_eq!(parts[1]["uri"], json!("file:///x"));
        // "hi" base64-encoded is "aGk=" — the link before it is never given a body.
        assert_eq!(parts[2]["type"], json!("image"));
        assert_eq!(parts[2]["data_b64"], json!("aGk="));
    }
}
