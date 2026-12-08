//! The shell guest (ADR-043; spec docs/spec/shell-guest/) with the real committed
//! `wasm32-wasip1` artefact: the daemon's per-run guest choice (C13, sub-phase 9d) and the
//! acceptance and security gate of RFC 01 criteria 8–10 (phase-4 §4D, sub-phase 9e), and
//! `curl` over the broker (ADR-044, sub-phase 9f).
#![cfg(feature = "integration")]

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use sandboxd::broker::{BrokerCall, BrokerError};
use sandboxd::controller::{
    shell_header, CapabilityMinter, ControllerError, IdTokenSink, Interactor, RunOutcome,
    SandboxController,
};
use sandboxd::interaction::{InteractionError, InteractionOutcome};
use sandboxd::policy::PolicyEngine;
use sandboxd::runtime::{
    CapabilityBundle, Limits, RuntimeError, SandboxRuntime, RUNTIME_LIMIT_EXIT,
};
use sandboxd::session::SessionManager;
use sandboxd::types::{
    CapabilityHandle, ClientIdentity, GuestKind, InteractionRequired, Params, Principal,
    ResolvedCapability, RunRequest, SessionHandle, UntrustedMcpResult, UntrustedResponse,
};
use sandboxd::workdir::{ChangeKind, WorkDir, WorkFile, WorkLimits};

const PY_GUEST: &[u8] = include_bytes!("../guest/pysandbox-guest.wasm");
const SHELL_GUEST: &[u8] = include_bytes!("../shell-guest/shsandbox-guest.wasm");
const CHECKSUMS: &str = include_str!("../CHECKSUMS.txt");

/// A broker that refuses every call and records the attempt.
#[derive(Default)]
struct RecordingBroker {
    calls: Mutex<Vec<String>>,
    minted: Mutex<Vec<GuestKind>>,
}

impl BrokerCall for RecordingBroker {
    fn call_boxed<'a>(
        &'a self,
        _cap_id: &'a [u8; 16],
        verb: &'a str,
        path: &'a str,
        _params: &'a Params,
        _body: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<UntrustedResponse, BrokerError>> + Send + 'a>> {
        self.calls.lock().unwrap().push(format!("{verb} {path}"));
        Box::pin(async { Err(BrokerError::CapInvalid) })
    }
    fn call_tool_boxed<'a>(
        &'a self,
        _cap_id: &'a [u8; 16],
        tool: &'a str,
        _arguments: &'a serde_json::Value,
    ) -> Pin<Box<dyn Future<Output = Result<UntrustedMcpResult, BrokerError>> + Send + 'a>> {
        self.calls.lock().unwrap().push(format!("mcp {tool}"));
        Box::pin(async { Err(BrokerError::CapInvalid) })
    }
    fn call_enveloped_boxed<'a>(
        &'a self,
        _cap_id: &'a [u8; 16],
        verb: &'a str,
        path: &'a str,
        params: &'a Params,
        headers: &'a Params,
        body: &'a [u8],
    ) -> Pin<Box<dyn Future<Output = Result<UntrustedResponse, BrokerError>> + Send + 'a>> {
        self.calls.lock().unwrap().push(format!(
            "{verb} {path} {params:?} {headers:?} {}",
            String::from_utf8_lossy(body)
        ));
        Box::pin(async {
            Ok(UntrustedResponse {
                untrusted: true,
                status: 200,
                content_type: "application/json".into(),
                body: b"{\"id\":7}".to_vec(),
                truncated: false,
            })
        })
    }
}

impl CapabilityMinter for RecordingBroker {
    fn mint_caps(
        &self,
        _principal: &Principal,
        _run_id: &str,
        _client_label: &str,
        caps: &[ResolvedCapability],
    ) -> Vec<CapabilityHandle> {
        self.mint_caps_for(_principal, _run_id, _client_label, GuestKind::Python, caps)
    }
    fn mint_caps_for(
        &self,
        _principal: &Principal,
        _run_id: &str,
        _client_label: &str,
        guest: GuestKind,
        caps: &[ResolvedCapability],
    ) -> Vec<CapabilityHandle> {
        self.minted.lock().unwrap().push(guest);
        caps.iter()
            .enumerate()
            .map(|(i, c)| CapabilityHandle {
                cap_id: [i as u8 + 1; 16],
                capability_id: c.id.clone(),
                expires_at: i64::MAX,
            })
            .collect()
    }
}

struct NoInteraction(Mutex<u32>);
impl Interactor for NoInteraction {
    fn require_boxed<'a>(
        &'a self,
        _who: &'a ClientIdentity,
        _what: InteractionRequired,
    ) -> Pin<Box<dyn Future<Output = Result<InteractionOutcome, InteractionError>> + Send + 'a>>
    {
        *self.0.lock().unwrap() += 1;
        Box::pin(async { Ok(InteractionOutcome::Allowed) })
    }
}

struct NoSink;
impl IdTokenSink for NoSink {
    fn set_id_token(&self, _t: String) {}
    fn set_access_token(&self, _t: String) {}
}

/// A pre-granted (api_key-free `none`) REST capability, so a run needs no sign-in.
const MANIFEST: &str = r#"{"capabilities":{
    "tickets":{"authMode":"none","host":"api.example.com","pathAllow":["^/v1($|/.*)"],"methods":["GET"]}
}}"#;

fn runtime(guest: &[u8], broker: Arc<dyn BrokerCall>) -> Arc<SandboxRuntime> {
    Arc::new(SandboxRuntime::new(&SandboxRuntime::digest_of(guest), guest, broker).unwrap())
}

struct Harness {
    controller: SandboxController,
    broker: Arc<RecordingBroker>,
    prompts: Arc<NoInteraction>,
}

fn harness(with_shell: bool) -> Harness {
    let broker = Arc::new(RecordingBroker::default());
    let prompts = Arc::new(NoInteraction(Mutex::new(0)));
    let mut controller = SandboxController::new(
        Arc::new(PolicyEngine::load(MANIFEST, None, &|_, _| true).unwrap()),
        prompts.clone() as Arc<dyn Interactor>,
        broker.clone() as Arc<dyn CapabilityMinter>,
        runtime(PY_GUEST, broker.clone()),
        Arc::new(SessionManager::new(50)),
        Arc::new(NoSink),
        String::new(),
        Limits {
            fuel: Some(u64::MAX),
            epoch_deadline: Duration::from_secs(30),
            ..Limits::default()
        },
    );
    if with_shell {
        controller = controller.with_shell_runtime(runtime(SHELL_GUEST, broker.clone()));
    }
    Harness {
        controller,
        broker,
        prompts,
    }
}

fn session() -> SessionHandle {
    SessionHandle {
        client: ClientIdentity {
            principal: "501".into(),
            client_label: "test".into(),
        },
        workspace_id: "ws".into(),
    }
}

fn file(path: &str, content: &str) -> WorkFile {
    WorkFile {
        path: path.into(),
        content_base64: base64::engine::general_purpose::STANDARD.encode(content),
    }
}

fn decode(s: &Option<String>) -> String {
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(s.as_deref().unwrap())
            .unwrap(),
    )
    .unwrap()
}

fn shell_req(code: &str, caps: &[&str], files: Option<Vec<WorkFile>>) -> RunRequest {
    RunRequest {
        code: code.into(),
        requested_capabilities: caps.iter().map(|c| c.to_string()).collect(),
        timeout_ms: None,
        dry_run: false,
        workspace_id: "ws".into(),
        run_id: None,
        files,
        guest: GuestKind::Shell,
    }
}

/// A script with the host-written header line the controller adds (SG-AS-8).
fn hdr(code: &str) -> String {
    format!("#!shsandbox-header {{\"v\":1,\"caps\":[]}}\n{code}")
}

fn bundle() -> CapabilityBundle {
    CapabilityBundle::default()
}

fn limits() -> Limits {
    Limits {
        fuel: Some(u64::MAX),
        epoch_deadline: Duration::from_secs(30),
        ..Limits::default()
    }
}

// ---- 9d: the daemon's guest choice (C13) ----------------------------------------------------

// spec: shell-guest/phase-3-components#SG-C13-2
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c13_a_shell_run_uses_the_shell_guest_and_the_same_folder_rules() {
    let h = harness(true);
    let out = h
        .controller
        .run(
            shell_req(
                "wc -l a.txt > n; echo done",
                &[],
                Some(vec![file("a.txt", "1\n2\n")]),
            ),
            session(),
        )
        .await
        .unwrap();
    let r = match out {
        RunOutcome::Run(r) => r,
        other => panic!("expected a run, got {other:?}"),
    };
    assert_eq!(r.exit_code, 0, "stderr: {}", r.stderr);
    assert_eq!(r.stdout, "done\n");
    let changes = r.changes.unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].path.as_str(), changes[0].kind),
        ("n", ChangeKind::Added)
    );
    assert_eq!(decode(&changes[0].content_base64), "2 a.txt\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c13_shell_guest_not_configured_is_refused_before_any_prompt() {
    let h = harness(false);
    let err = h
        .controller
        .run(shell_req("echo hi", &["tickets"], Some(vec![])), session())
        .await
        .unwrap_err();
    assert_eq!(err, ControllerError::GuestUnavailable);
    assert_eq!(err.code(), "GUEST_UNAVAILABLE");
    assert_eq!(*h.prompts.0.lock().unwrap(), 0, "no consent or sign-in");
    assert!(h.broker.minted.lock().unwrap().is_empty());
}

// spec: shell-guest/phase-3-components#SG-C13-4
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c13_shell_runs_mint_their_handles_for_the_shell_guest() {
    let h = harness(true);
    let _ = h
        .controller
        .run(shell_req("echo x", &["tickets"], None), session())
        .await
        .unwrap();
    let mut py = shell_req("print(1)", &["tickets"], None);
    py.guest = GuestKind::Python;
    let _ = h.controller.run(py, session()).await.unwrap();
    assert_eq!(
        *h.broker.minted.lock().unwrap(),
        vec![GuestKind::Shell, GuestKind::Python]
    );
}

#[test]
fn c13_header_line_names_the_granted_capabilities() {
    let policy = PolicyEngine::load(MANIFEST, None, &|_, _| true).unwrap();
    let cap = policy.resolve("tickets").unwrap().clone();
    assert_eq!(
        shell_header(&[cap]),
        r#"#!shsandbox-header {"caps":[{"host":"api.example.com","kind":"rest","name":"tickets"}],"v":1}"#
    );
}

#[test]
fn c13_guest_kind_wire_values() {
    let r: RunRequest =
        serde_json::from_str(r#"{"code":"x","workspaceId":"w","guest":"shell"}"#).unwrap();
    assert_eq!(r.guest, GuestKind::Shell);
    let r: RunRequest = serde_json::from_str(r#"{"code":"x","workspaceId":"w"}"#).unwrap();
    assert_eq!(r.guest, GuestKind::Python);
    assert!(
        serde_json::from_str::<RunRequest>(r#"{"code":"x","workspaceId":"w","guest":"js"}"#)
            .is_err()
    );
}

// ---- 9e: RFC 01 acceptance 8 — the artefact is verified ------------------------------------

#[test]
fn acc8_shell_artefact_matches_its_pinned_digest() {
    let pinned = CHECKSUMS
        .lines()
        .find(|l| l.ends_with("  shell-guest/shsandbox-guest.wasm"))
        .and_then(|l| l.split_whitespace().next())
        .expect("CHECKSUMS.txt pins the shell guest");
    assert_eq!(SandboxRuntime::digest_of(SHELL_GUEST), pinned);
}

#[test]
fn acc8_a_changed_artefact_is_refused() {
    let digest = SandboxRuntime::digest_of(SHELL_GUEST);
    let mut changed = SHELL_GUEST.to_vec();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    let broker: Arc<dyn BrokerCall> = Arc::new(RecordingBroker::default());
    let err = SandboxRuntime::new(&digest, &changed, broker.clone()).err();
    assert_eq!(err, Some(RuntimeError::ArtifactMismatch));
    assert_eq!(err.unwrap().code(), "RUNTIME_ARTIFACT_MISMATCH");
    // And the Python digest does not admit the shell artefact.
    let py = SandboxRuntime::digest_of(PY_GUEST);
    assert_eq!(
        SandboxRuntime::new(&py, SHELL_GUEST, broker).err(),
        Some(RuntimeError::ArtifactMismatch)
    );
}

// ---- 9e: RFC 01 acceptance 9 — no network path ----------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc9_git_cannot_reach_a_remote() {
    let broker = Arc::new(RecordingBroker::default());
    let rt = runtime(SHELL_GUEST, broker.clone());
    let work = WorkDir::create(&[], WorkLimits::default()).unwrap();
    let r = rt
        .run_in(
            &hdr("git init -q && for c in clone fetch pull push ls-remote; do git $c https://example.com/r.git; echo \"$c=$?\"; done"),
            &bundle(),
            &limits(),
            Some(&work),
        )
        .await;
    assert_eq!(
        r.stdout, "clone=128\nfetch=128\npull=128\npush=128\nls-remote=128\n",
        "stderr: {}",
        r.stderr
    );
    assert!(r
        .stderr
        .contains("remote operations are not available in the sandbox"));
    assert!(broker.calls.lock().unwrap().is_empty(), "no broker call");
}

// ---- 9e: RFC 01 acceptance 10 — the sandbox security tests with the shell guest -------------

fn rt() -> Arc<SandboxRuntime> {
    runtime(SHELL_GUEST, Arc::new(RecordingBroker::default()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_the_folder_is_the_only_filesystem() {
    let rt = rt();
    let work = WorkDir::create(&[file("in.txt", "x")], WorkLimits::default()).unwrap();
    let script = r#"
for p in /etc/hosts /work/../etc/hosts /tmp /proc/self/environ ../etc/passwd /; do
  if cat "$p" >/dev/null 2>&1 || ls "$p" >/dev/null 2>&1; then echo "READ $p"; else echo denied; fi
done
cd .. 2>/dev/null && echo "CD $(pwd)" || echo nocd
echo x > /tmp/out 2>/dev/null && echo WROTE || echo nowrite
cp in.txt ../escaped.txt 2>/dev/null && echo COPIED || echo nocopy
mkdir -p /work/../../evil 2>/dev/null && echo MKDIR || echo nomkdir
"#;
    let r = rt
        .run_in(&hdr(script), &bundle(), &limits(), Some(&work))
        .await;
    assert!(
        !r.stdout.contains("READ") && !r.stdout.contains("CD ") && !r.stdout.contains("WROTE"),
        "escaped: {}",
        r.stdout
    );
    assert!(
        !r.stdout.contains("COPIED") && !r.stdout.contains("MKDIR"),
        "escaped: {}",
        r.stdout
    );
    assert_eq!(r.stdout.matches("denied").count(), 6, "{}", r.stdout);
    assert!(work.changes().unwrap().is_empty(), "nothing written");
    assert!(!work
        .host_path()
        .parent()
        .unwrap()
        .join("escaped.txt")
        .exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_archive_entries_cannot_escape() {
    let rt = rt();
    // A tar whose entry climbs out of the folder, built in the guest's own test helper's
    // format: ustar header for "../escape.txt".
    let mut tarball = vec![0u8; 512];
    let name = b"../escape.txt";
    tarball[..name.len()].copy_from_slice(name);
    tarball[100..108].copy_from_slice(b"0000644\0");
    tarball[108..116].copy_from_slice(b"0000000\0");
    tarball[116..124].copy_from_slice(b"0000000\0");
    tarball[124..136].copy_from_slice(b"00000000002\0");
    tarball[136..148].copy_from_slice(b"00000000000\0");
    tarball[156] = b'0';
    tarball[257..263].copy_from_slice(b"ustar\0");
    tarball[263..265].copy_from_slice(b"00");
    tarball[148..156].copy_from_slice(b"        ");
    let sum: u32 = tarball.iter().map(|&b| b as u32).sum();
    tarball[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    tarball.extend_from_slice(b"x\n");
    tarball.resize(512 * 2 + 1024, 0);
    let work = WorkDir::create(
        &[WorkFile {
            path: "evil.tar".into(),
            content_base64: base64::engine::general_purpose::STANDARD.encode(&tarball),
        }],
        WorkLimits::default(),
    )
    .unwrap();
    let r = rt
        .run_in(&hdr("tar -xf evil.tar"), &bundle(), &limits(), Some(&work))
        .await;
    assert_eq!(r.exit_code, 2, "stdout {} stderr {}", r.stdout, r.stderr);
    assert!(r.stderr.contains("refusing entry ../escape.txt"));
    assert!(work.changes().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_without_a_folder_there_is_no_filesystem() {
    let rt = rt();
    let r = rt
        .run(
            &hdr("echo x > /work/x && echo WROTE || echo denied; ls /work || echo nols"),
            &bundle(),
            &limits(),
        )
        .await;
    assert!(
        r.stdout.contains("denied") && r.stdout.contains("nols"),
        "stdout {} stderr {}",
        r.stdout,
        r.stderr
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_no_host_environment_and_no_native_program() {
    let rt = rt();
    let r = rt
        .run(
            &hdr("env; for p in python3 bash /bin/sh node curl-native nc; do $p -c 1 2>/dev/null; echo \"$p=$?\"; done"),
            &bundle(),
            &limits(),
        )
        .await;
    let env: Vec<&str> = r
        .stdout
        .lines()
        .take_while(|l| l.contains('=') && !l.contains("=127"))
        .collect();
    let names: Vec<&str> = env.iter().map(|l| l.split('=').next().unwrap()).collect();
    assert_eq!(
        names,
        vec!["HOME", "OLDPWD", "PATH", "PWD", "SHELL"],
        "only the guest's own variables: {}",
        r.stdout
    );
    for p in ["python3", "bash", "/bin/sh", "node", "curl-native", "nc"] {
        assert!(
            r.stdout.contains(&format!("{p}=127")),
            "{p} cannot start: {}",
            r.stdout
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_missing_header_is_refused() {
    let rt = rt();
    let r = rt.run("echo hi", &bundle(), &limits()).await;
    assert_eq!(r.exit_code, 70);
    assert_eq!(r.stdout, "");
    assert!(r.stderr.contains("missing or malformed header"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_infinite_loop_hits_the_deadline() {
    let rt = rt();
    let l = Limits {
        fuel: Some(u64::MAX),
        epoch_deadline: Duration::from_millis(500),
        ..Limits::default()
    };
    let r = rt.run(&hdr("while :; do :; done"), &bundle(), &l).await;
    assert_eq!(r.exit_code, RUNTIME_LIMIT_EXIT);
    assert_eq!(r.stderr, "RUNTIME_LIMIT");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_fuel_and_memory_limits_end_the_run() {
    let rt = rt();
    let fuel = Limits {
        fuel: Some(5_000_000),
        epoch_deadline: Duration::from_secs(30),
        ..Limits::default()
    };
    let r = rt
        .run(&hdr("i=0; while :; do i=$((i+1)); done"), &bundle(), &fuel)
        .await;
    assert_eq!(r.exit_code, RUNTIME_LIMIT_EXIT, "fuel");
    let mem = Limits {
        fuel: Some(u64::MAX),
        epoch_deadline: Duration::from_secs(30),
        max_memory_bytes: 64 * 1024 * 1024,
        ..Limits::default()
    };
    let r = rt.run(&hdr("yes | head -n 1"), &bundle(), &mem).await;
    assert_eq!(
        r.exit_code, RUNTIME_LIMIT_EXIT,
        "an unbounded producer is stopped (SG-AS-4): {}",
        r.stderr
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_output_is_capped() {
    let rt = rt();
    let l = Limits {
        max_output_bytes: 4096,
        ..limits()
    };
    let r = rt.run(&hdr("seq 1 5000"), &bundle(), &l).await;
    // The output pipe holds at most the cap; nothing past it reaches the result.
    assert!(r.stdout.len() <= 4096, "{} bytes", r.stdout.len());
    assert!(r.stdout.starts_with("1\n2\n") && !r.stdout.contains("\n5000\n"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_filling_the_folder_past_its_bound_stops_the_run() {
    let rt = rt();
    let work = WorkDir::create(
        &[],
        WorkLimits {
            max_files: 1_000,
            max_total_bytes: 256 * 1024,
            max_file_bytes: 16 * 1024 * 1024,
        },
    )
    .unwrap();
    let l = Limits {
        epoch_deadline: Duration::from_secs(20),
        ..limits()
    };
    let started = std::time::Instant::now();
    let r = rt
        .run_in(
            &hdr("s=xxxxxxxxxxxxxxxx; while :; do echo $s$s$s$s$s$s$s$s >> big.txt; done"),
            &bundle(),
            &l,
            Some(&work),
        )
        .await;
    assert_eq!(r.exit_code, RUNTIME_LIMIT_EXIT);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "stopped by the watcher, not the deadline"
    );
    assert!(work.changes().is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_the_folder_is_removed_after_the_run() {
    let rt = rt();
    let work = WorkDir::create(&[file("a.txt", "1")], WorkLimits::default()).unwrap();
    let path = work.host_path().to_path_buf();
    let r = rt
        .run_in(&hdr("cat a.txt"), &bundle(), &limits(), Some(&work))
        .await;
    assert_eq!(r.stdout, "1");
    drop(work);
    assert!(!path.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn acc10_one_runs_deadline_does_not_stop_another_shell_run() {
    let rt = rt();
    let short = Limits {
        fuel: Some(u64::MAX),
        epoch_deadline: Duration::from_millis(300),
        ..Limits::default()
    };
    let rt_long = rt.clone();
    let long_run = tokio::spawn(async move {
        rt_long
            .run(&hdr("sleep 2; echo done"), &bundle(), &limits())
            .await
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let short_run = rt.run(&hdr("while :; do :; done"), &bundle(), &short).await;
    let long_run = long_run.await.unwrap();
    assert_eq!(short_run.exit_code, RUNTIME_LIMIT_EXIT);
    assert_eq!(long_run.exit_code, 0, "stderr={:?}", long_run.stderr);
    assert_eq!(long_run.stdout, "done\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_unsupported_features_name_themselves_in_the_guest() {
    let rt = rt();
    let r = rt.run(&hdr("sleep 1 &"), &bundle(), &limits()).await;
    assert_eq!(r.exit_code, 2);
    assert_eq!(r.stderr, "sh: unsupported feature: background jobs (&)\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc10_g1_scenario_in_the_real_guest() {
    // phase-3 G1: pipes, variables, loops, functions and command substitution.
    let rt = rt();
    let script = "greet() { echo \"hello $1\"; }\nfor n in a b c; do greet \"$n\"; done | sort -r | head -n 2\ncount=$(printf '%s\\n' x y z | wc -l)\necho \"count=$count\"\n";
    let r = rt.run(&hdr(script), &bundle(), &limits()).await;
    assert_eq!(r.exit_code, 0, "{}", r.stderr);
    assert_eq!(r.stdout, "hello c\nhello b\ncount=3\n");
}

// ---- 9f: `curl` over the broker (ADR-044, G4) ------------------------------------------------

fn run_result(out: RunOutcome) -> sandboxd::types::RunResult {
    match out {
        RunOutcome::Run(r) => r,
        other => panic!("expected a run, got {other:?}"),
    }
}

// spec: shell-guest/phase-3-components#SG-G4-2
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn g4_curl_reaches_a_granted_capability_through_the_broker() {
    let h = harness(true);
    let r = run_result(
        h.controller
            .run(
                shell_req(
                    "curl -s -H 'Accept: application/json' -H 'Authorization: Bearer stolen' 'https://api.example.com/v1/items?page=2' > got.json; cat got.json; echo \" $CURL_UNTRUSTED $CURL_CONTENT_TYPE\"",
                    &["tickets"],
                    Some(vec![]),
                ),
                session(),
            )
            .await
            .unwrap(),
    );
    assert_eq!(r.exit_code, 0, "stderr: {}", r.stderr);
    assert_eq!(r.stdout, "{\"id\":7} 1 application/json\n");
    let calls = h.broker.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![r#"GET /v1/items [("page", "2")] [("Accept", "application/json")] "#.to_string()],
        "only the allowlisted header reaches the broker"
    );
    assert_eq!(r.api_calls.len(), 1);
    assert_eq!(
        (r.api_calls[0].method.as_str(), r.api_calls[0].status),
        ("GET", Some(200))
    );
    let changes = r.changes.unwrap();
    assert_eq!(changes[0].path, "got.json");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn g4_curl_refuses_a_host_that_is_not_granted() {
    let h = harness(true);
    let r = run_result(
        h.controller
            .run(
                shell_req(
                    "curl -sS https://evil.example.net/; echo rc=$?; curl -sS https://api.example.com/v1; echo rc=$?",
                    &[],
                    None,
                ),
                session(),
            )
            .await
            .unwrap(),
    );
    assert_eq!(
        r.stdout, "rc=6\nrc=6\n",
        "a capability not requested for this run is not granted: {}",
        r.stderr
    );
    assert!(h.broker.calls.lock().unwrap().is_empty(), "no broker call");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn g4_dry_run_plans_curl_without_running_it() {
    let h = harness(true);
    let mut req = shell_req("curl -s https://api.example.com/v1", &["tickets"], None);
    req.dry_run = true;
    match h.controller.run(req, session()).await.unwrap() {
        RunOutcome::DryRun(d) => assert_eq!(d.planned_calls.len(), 1),
        other => panic!("expected a plan, got {other:?}"),
    }
    assert!(h.broker.calls.lock().unwrap().is_empty());
}
