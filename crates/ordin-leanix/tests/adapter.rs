//! One test per Gherkin scenario of LeanixAdapter.md (exact title in the comment above each), with
//! LeanIX as a wiremock stub serving the committed fixtures and the window as `FakeSignInWindow`.
//! No request leaves for any host but the stub: the adapter's test base fails the test otherwise.

mod support;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ordin_leanix::{
    BookmarkId, BulkRead, BulkRelation, FactSheetId, FactSheetList, FactSheetRead,
    FakeSignInWindow, GraphqlName, LeanixAddress, LeanixError, LeanixSite, Patch, PhaseName,
    WindowError, WriteError,
};
use serde_json::{json, Value};
use support::*;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, ResponseTemplate};

fn read_with_parent() -> FactSheetRead {
    FactSheetRead {
        id: FactSheetId(FS_ID.into()),
        fs_type: Some(GraphqlName("BusinessCapability".into())),
        fields: vec![GraphqlName("description".into())],
        relations: vec![GraphqlName("relToParent".into())],
        lifecycle: true,
    }
}

fn one_patch() -> Vec<Patch> {
    vec![Patch::replace_json("/description", &json!("Insight")).unwrap()]
}

fn code(e: &LeanixError) -> &'static str {
    e.code
}

// Scenario: Happy path — the address names the host and the workspace, and every request goes there with the pass
#[tokio::test]
async fn happy_path_the_address_names_the_host_and_workspace() {
    let env = Env::new().await;
    let pass = env.connected("PASS-1", 3600, "RENEW-1").await;
    assert_eq!(env.window.shown(), vec![PAGE.to_owned()]);
    let kept = env.identity.leanix_access().await.unwrap().unwrap();
    assert_eq!((kept.host.as_str(), kept.workspace.as_str()), (HOST, WS));
    env.fact_sheet_reply().await;
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    let site = LeanixSite::parse(ADDRESS).unwrap();
    assert_eq!(site.workspace_hint.as_deref(), Some(WS));
    let address = LeanixAddress {
        host: site.host,
        workspace: WS.into(),
    };
    assert_eq!(
        address.api_base().join("graphql").unwrap().as_str(),
        "https://xx-1.leanix.net/services/pathfinder/v1/graphql"
    );
    let graphql = env.requests_to(GRAPHQL).await;
    assert_eq!(graphql.len(), 2, "workspace check and the read");
    for r in graphql {
        assert_eq!(bearer(&r), format!("Bearer {pass}"));
    }
}

// Scenario Outline: Error path — a bad address is refused before any window opens
#[tokio::test]
async fn error_path_a_bad_address_is_refused_before_any_window_opens() {
    let env = Env::new().await;
    for address in [
        "http://xx-1.leanix.net/AcmeWs/",
        "https://xx-1.example.com/AcmeWs/",
        "https://leanix.net/AcmeWs/",
        "https://user@xx-1.leanix.net/AcmeWs/",
        "https://xx-1.leanix.net:8443/AcmeWs/",
    ] {
        let e = env.adapter.connect(address).await.unwrap_err();
        assert_eq!(code(&e), "LEANIX_ADDRESS_INVALID", "{address}");
    }
    assert!(env.window.shown().is_empty());
    assert!(env.mock.received_requests().await.unwrap().is_empty());
}

// The address need not name the workspace, or may name something else: the signed-in page decides.
#[tokio::test]
async fn happy_path_the_workspace_comes_from_the_signed_in_page() {
    for (address, opened) in [
        ("https://xx-1.leanix.net", "https://xx-1.leanix.net/"),
        (
            "https://xx-1.leanix.net/login",
            "https://xx-1.leanix.net/login/",
        ),
        ("https://xx-1.leanix.net/a.html", "https://xx-1.leanix.net/"),
    ] {
        let env = Env::new().await;
        env.connected("PASS-1", 3600, "RENEW-1").await;
        env.adapter.forget_session().await.unwrap();
        let kept = env.identity.leanix_access().await.unwrap().unwrap();
        env.identity.sign_out(kept.credential_id).await.unwrap();
        env.window.set_workspace(WS);
        env.window
            .set_sign_in(Ok((jwt("PASS-2", T + 3600), jwt("RENEW-2", T + 86_400))));
        let ws = env.adapter.connect(address).await.unwrap();
        assert_eq!((ws.host.as_str(), ws.workspace.as_str()), (HOST, WS));
        assert_eq!(env.window.shown().last().unwrap(), opened);
        let kept = env.identity.leanix_access().await.unwrap().unwrap();
        assert_eq!(kept.workspace, WS, "{address}");
    }
}

// Signing in again to another workspace changes nothing.
#[tokio::test]
async fn error_path_signing_in_again_to_another_workspace_is_refused() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    env.window.set_workspace("OtherWs");
    let e = env.adapter.sign_in_again().await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_ALREADY_CONNECTED");
    let kept = env.identity.leanix_access().await.unwrap().unwrap();
    assert_eq!(kept.workspace, WS);
}

// Signed in, but the passes can't be read
#[tokio::test]
async fn error_path_a_sign_in_that_cannot_be_read_ends_with_a_message() {
    let env = Env::new().await;
    env.window.set_sign_in(Err(WindowError::Unreadable));
    let e = env.adapter.connect(PAGE).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_FAILED");
}

// Scenario: Error path — the person closes the sign-in window
#[tokio::test]
async fn error_path_the_person_closes_the_sign_in_window() {
    let env = Env::new().await;
    env.window.set_sign_in(Err(WindowError::ClosedByPerson));
    let e = env.adapter.connect(PAGE).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_CANCELLED");
    assert!(env.identity.leanix_address().await.unwrap().is_none());
}

// Scenario: Edge case — twenty concurrent calls within the renewal margin cause one renewal request
#[tokio::test]
async fn edge_case_twenty_concurrent_calls_cause_one_renewal_request() {
    let env = Env::new().await;
    env.connected("PASS-1", 240, "RENEW-1").await;
    let pass2 = jwt("PASS-2", T + 3600);
    Mock::given(method("POST"))
        .and(path(RENEWAL))
        .respond_with(
            json_reply(
                json!({ "access_token": pass2, "refresh_token": jwt("RENEW-2", T + 86_400) })
                    .to_string(),
            )
            .set_delay(Duration::from_millis(200)),
        )
        .mount(&env.mock)
        .await;
    env.fact_sheet_reply().await;
    let mut calls = tokio::task::JoinSet::new();
    for _ in 0..20 {
        let adapter = Arc::clone(&env.adapter);
        calls.spawn(async move { adapter.fact_sheet(&read_with_parent()).await });
    }
    while let Some(done) = calls.join_next().await {
        done.unwrap().unwrap();
    }
    assert_eq!(env.requests_to(RENEWAL).await.len(), 1);
    let reads = env.fact_sheet_requests().await;
    assert_eq!(reads.len(), 20);
    assert!(reads.iter().all(|r| bearer(r) == format!("Bearer {pass2}")));
    assert_eq!(env.window.shown().len(), 1, "only the sign-in of connect");
}

// Scenario: Happy path — the renewal request has the page's shape and no cookie
#[tokio::test]
async fn happy_path_the_renewal_request_has_the_pages_shape_and_no_cookie() {
    let env = Env::new().await;
    env.connected("PASS-1", 240, "RENEW-1").await;
    let renew1 = jwt("RENEW-1", T + 14 * 86_400);
    env.renewal_answers("PASS-2", 3600, "RENEW-2").await;
    env.fact_sheet_reply().await;
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    let renewal = env.requests_to(RENEWAL).await;
    assert_eq!(renewal.len(), 1);
    let r = &renewal[0];
    assert_eq!(r.method.as_str(), "POST");
    assert_eq!(r.url.path(), "/services/mtm/v1/oauth2/token");
    assert_eq!(
        r.headers.get("content-type").unwrap().to_str().unwrap(),
        "application/x-www-form-urlencoded"
    );
    let form: Vec<(String, String)> = url::form_urlencoded::parse(&r.body)
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let names: Vec<&str> = form.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        names,
        ["refresh_token", "client_id", "grant_type", "workspace"]
    );
    let value = |k: &str| {
        form.iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    assert_eq!(value("refresh_token"), renew1);
    assert_eq!(value("client_id"), "local");
    assert_eq!(value("grant_type"), "refresh_token");
    assert_eq!(value("workspace"), "AcmeWs");
    for absent in [
        "cookie",
        "authorization",
        "cache-control",
        "www-authenticate",
        "x-frontend-name",
        "x-pfweb-build",
        "traceparent",
    ] {
        assert!(r.headers.get(absent).is_none(), "{absent}");
    }
}

// Scenario: Happy path — a renewal rotates the renewal pass and writes both back to the window
#[tokio::test]
async fn happy_path_a_renewal_rotates_the_renewal_pass_and_writes_both_back() {
    let env = Env::new().await;
    env.connected("PASS-1", 240, "RENEW-1").await;
    let renew1 = jwt("RENEW-1", T + 14 * 86_400);
    let (pass2, renew2) = (jwt("PASS-2", T + 240), jwt("RENEW-2", T + 86_400));
    let (pass3, renew3) = (jwt("PASS-3", T + 3600), jwt("RENEW-3", T + 86_400));
    for (sent, pass, renewal) in [(&renew1, &pass2, &renew2), (&renew2, &pass3, &renew3)] {
        Mock::given(method("POST"))
            .and(path(RENEWAL))
            .and(body_string_contains(format!("refresh_token={sent}&")))
            .respond_with(json_reply(
                json!({ "access_token": pass, "refresh_token": renewal }).to_string(),
            ))
            .expect(1)
            .mount(&env.mock)
            .await;
    }
    env.fact_sheet_reply().await;
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    assert_eq!(
        env.window.stores(),
        vec![(pass2, renew2), (pass3.clone(), renew3)]
    );
    let last = env.fact_sheet_requests().await.pop().unwrap();
    assert_eq!(bearer(&last), format!("Bearer {pass3}"));
}

// Scenario: Edge case — the pass is reused until the renewal margin
#[tokio::test]
async fn edge_case_the_pass_is_reused_until_the_renewal_margin() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    env.renewal_answers("PASS-2", 7200, "RENEW-2").await;
    env.fact_sheet_reply().await;
    for t in [T + 1800, T + 3299] {
        env.at(t);
        env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    }
    assert!(env.requests_to(RENEWAL).await.is_empty());
    env.at(T + 3301);
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    assert_eq!(env.requests_to(RENEWAL).await.len(), 1);
}

// Scenario: Error path — a refused renewal asks for sign-in without showing a window
#[tokio::test]
async fn error_path_a_refused_renewal_asks_for_sign_in_without_a_window() {
    let env = Env::new().await;
    env.connected("PASS-1", 60, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(RENEWAL))
        .respond_with(ResponseTemplate::new(401))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    let marked = env.identity.leanix_access().await.err().map(|e| {
        use ordin_types::CodedError as _;
        e.code()
    });
    assert_eq!(
        marked,
        Some("CRED_SIGN_IN_REQUIRED"),
        "report_refused was called"
    );
    assert_eq!(env.window.shown().len(), 1, "only the sign-in of connect");
    let again = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(code(&again), "LEANIX_SIGN_IN_NEEDED");
    assert_eq!(env.requests_to(RENEWAL).await.len(), 1);
}

// Scenario: Error path — a renewal reply without a pass is a refusal
#[tokio::test]
async fn error_path_a_renewal_reply_without_a_pass_is_a_refusal() {
    let env = Env::new().await;
    env.connected("PASS-1", 60, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(RENEWAL))
        .respond_with(json_reply(
            json!({ "refresh_token": jwt("RENEW-2", T + 86_400) }).to_string(),
        ))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    assert!(!env.adapter.holds_pass_for_tests().await);
}

// Scenario: Error path — a renewal that cannot reach LeanIX does not ask for sign-in
#[tokio::test]
async fn error_path_a_renewal_that_cannot_reach_leanix_does_not_ask_for_sign_in() {
    let env = Env::new().await;
    env.connected("PASS-1", 60, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(RENEWAL))
        .respond_with(ResponseTemplate::new(503))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_UNAVAILABLE");
    assert!(e.retryable);
    assert!(
        env.identity.leanix_access().await.unwrap().is_some(),
        "not marked"
    );
    let _ = env.adapter.fact_sheet(&read_with_parent()).await;
    assert_eq!(env.requests_to(RENEWAL).await.len(), 2);
}

// Scenario: Happy path — after a restart the adapter reads the stored passes and carries on without a sign-in
#[tokio::test]
async fn happy_path_after_a_restart_the_stored_passes_are_read() {
    let env = Env::new().await;
    env.identity.save_leanix_address(HOST, WS).await.unwrap();
    let window = Arc::new(FakeSignInWindow::default());
    let stored = jwt("STORED", T + 1800);
    window.set_stored(Ok((stored.clone(), jwt("RENEW-S", T + 86_400))));
    let adapter = env.restarted(&window);
    env.fact_sheet_reply().await;
    adapter.fact_sheet(&read_with_parent()).await.unwrap();
    assert_eq!(window.read_stored_calls(), 1);
    assert!(window.shown().is_empty());
    assert!(env.requests_to(RENEWAL).await.is_empty());
    assert_eq!(
        bearer(&env.fact_sheet_requests().await[0]),
        format!("Bearer {stored}")
    );
}

// Scenario: Error path — after a restart a stored renewal pass that LeanIX refuses asks for sign-in
#[tokio::test]
async fn error_path_after_a_restart_a_refused_stored_renewal_pass_asks_for_sign_in() {
    let env = Env::new().await;
    env.identity.save_leanix_address(HOST, WS).await.unwrap();
    let window = Arc::new(FakeSignInWindow::default());
    window.set_stored(Ok((jwt("OLD", T - 600), jwt("RENEW-OLD", T + 86_400))));
    Mock::given(method("POST"))
        .and(path(RENEWAL))
        .respond_with(ResponseTemplate::new(400))
        .mount(&env.mock)
        .await;
    let adapter = env.restarted(&window);
    let e = adapter.fact_sheet(&read_with_parent()).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    assert!(window.shown().is_empty());
    assert_eq!(env.requests_to(RENEWAL).await.len(), 1);
}

// Scenario: Error path — a window that holds no stored passes asks for sign-in
#[tokio::test]
async fn error_path_a_window_with_no_stored_passes_asks_for_sign_in() {
    let env = Env::new().await;
    env.identity.save_leanix_address(HOST, WS).await.unwrap();
    let window = Arc::new(FakeSignInWindow::default());
    window.set_stored(Err(WindowError::Unavailable));
    let adapter = env.restarted(&window);
    let e = adapter.fact_sheet(&read_with_parent()).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    assert!(window.shown().is_empty());
    assert!(env.mock.received_requests().await.unwrap().is_empty());
}

// Scenario: Edge case — a failed write-back does not fail the call
#[tokio::test]
async fn edge_case_a_failed_write_back_does_not_fail_the_call() {
    let env = Env::new().await;
    env.connected("PASS-1", 240, "RENEW-1").await;
    let (pass2, _) = env.renewal_answers("PASS-2", 3600, "RENEW-2").await;
    env.window.set_store_answer(Err(WindowError::TimedOut));
    env.fact_sheet_reply().await;
    let logs = Captured::default();
    let guard = logs.install();
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    drop(guard);
    assert_eq!(
        bearer(&env.fact_sheet_requests().await[0]),
        format!("Bearer {pass2}")
    );
    assert!(logs.text().contains("leanix.passes_store_failed"));
}

// Scenario: Happy path — sign in again clears the need
#[tokio::test]
async fn happy_path_sign_in_again_clears_the_need() {
    let env = Env::new().await;
    let credential = env.identity.save_leanix_address(HOST, WS).await.unwrap();
    env.identity
        .report_refused(credential.id, "LEANIX_SIGN_IN_NEEDED")
        .await
        .unwrap();
    env.window
        .set_sign_in(Ok((jwt("PASS-A", T + 3600), jwt("RENEW-A", T + 86_400))));
    env.tenant_check().await;
    let workspace = env.adapter.sign_in_again().await.unwrap();
    assert_eq!(
        (workspace.host.as_str(), workspace.workspace.as_str()),
        (HOST, WS)
    );
    assert_eq!(env.window.shown(), vec![PAGE.to_owned()]);
    assert_eq!(
        env.identity
            .leanix_access()
            .await
            .unwrap()
            .unwrap()
            .credential_id,
        credential.id
    );
    env.fact_sheet_reply().await;
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
}

// Scenario: Error path — the pass never leaves memory
#[tokio::test]
async fn error_path_the_pass_never_leaves_memory() {
    let env = Env::new().await;
    let logs = Captured::default();
    let guard = logs.install();
    env.connected("SECRET-PASS", 240, "SECRET-RENEWAL").await;
    env.renewal_answers("SECRET-PASS-2", 3600, "SECRET-RENEWAL-2")
        .await;
    env.fact_sheet_reply().await;
    let read = env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    Mock::given(method("GET"))
        .and(path("/services/pathfinder/v1/models/dataModel"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&env.mock)
        .await;
    let failing = env.adapter.data_model().await.unwrap_err();
    drop(guard);
    let mut texts = vec![
        logs.text(),
        format!("{failing:?} {failing}"),
        format!("{:?}", env.adapter),
        serde_json::to_string(&read).unwrap(),
        serde_json::to_string(&env.adapter.workspace().await.unwrap()).unwrap(),
    ];
    for c in ordin_leanix::ALL_CODES {
        let e = LeanixError {
            code: c,
            detail: None,
            retryable: false,
        };
        texts.push(format!("{e:?} {e}"));
        let w = WriteError::Refused(e);
        texts.push(format!("{w:?} {w}"));
    }
    texts.push(format!(
        "{:?} {}",
        WriteError::UnknownOutcome,
        WriteError::UnknownOutcome
    ));
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT c.account_label || c.keychain_ref, m.provider_host || coalesce(m.display_name,''), coalesce(m.last_error_code,'') \
         FROM credentials c JOIN credential_meta m ON m.credential_id = c.id",
    )
    .fetch_all(&env.pool)
    .await
    .unwrap();
    texts.push(format!("{rows:?}"));
    assert!(
        logs.text().contains("leanix.pass_renewed"),
        "the renewal was captured"
    );
    for text in &texts {
        for secret in ["SECRET-PASS", "SECRET-RENEWAL", "Bearer"] {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    }
}

// Scenario: Happy path — a check-only run reports the next revision and saves nothing
#[tokio::test]
async fn happy_path_a_check_only_run_reports_the_next_revision() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("CheckUpdateFactSheet"))
        .respond_with(json_reply(fixture("graphql-check-only-update.json")))
        .mount(&env.mock)
        .await;
    let checked = env
        .adapter
        .check_update_fact_sheet(&FactSheetId(FS_ID.into()), Some(5), &one_patch())
        .await
        .unwrap();
    assert_eq!(checked.next_rev, Some(6));
    let body: Value =
        serde_json::from_slice(&env.requests_to(GRAPHQL).await.pop().unwrap().body).unwrap();
    assert!(body["query"]
        .as_str()
        .unwrap()
        .contains("validateOnly: true"));
}

// Scenario: Error path — a refused check-only run returns LeanIX's message
#[tokio::test]
async fn error_path_a_refused_check_only_run_returns_leanixs_message() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("CheckUpdateFactSheet"))
        .respond_with(json_reply(fixture("graphql-refused-update.json")))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .check_update_fact_sheet(&FactSheetId(FS_ID.into()), Some(5), &one_patch())
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_GRAPHQL_ERROR");
    assert!(e
        .detail
        .unwrap()
        .starts_with("Validation error (UnknownArgument@[updateFactSheet])"));
}

// Scenario: Happy path — an apply request never carries the check-only flag
#[tokio::test]
async fn happy_path_an_apply_request_never_carries_the_check_only_flag() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("CheckUpdateFactSheet"))
        .respond_with(json_reply(fixture("graphql-check-only-update.json")))
        .mount(&env.mock)
        .await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("mutation UpdateFactSheet"))
        .respond_with(json_reply(
            json!({ "data": { "updateFactSheet": { "factSheet": {
                "id": FS_ID, "name": "Customer Analytics and Reporting", "type": "BusinessCapability", "rev": 6
            } } } })
            .to_string(),
        ))
        .mount(&env.mock)
        .await;
    let id = FactSheetId(FS_ID.into());
    env.adapter
        .check_update_fact_sheet(&id, Some(5), &one_patch())
        .await
        .unwrap();
    let applied = env
        .adapter
        .update_fact_sheet(&id, Some(5), &one_patch())
        .await
        .unwrap();
    assert_eq!(applied.rev, Some(6));
    let bodies: Vec<Value> = env
        .requests_to(GRAPHQL)
        .await
        .iter()
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    let check = bodies
        .iter()
        .find(|b| b["query"].as_str().unwrap().contains("CheckUpdate"))
        .unwrap();
    let apply = bodies
        .iter()
        .find(|b| {
            b["query"]
                .as_str()
                .unwrap()
                .contains("mutation UpdateFactSheet")
        })
        .unwrap();
    assert!(!apply["query"].as_str().unwrap().contains("validateOnly"));
    assert_eq!(apply["variables"]["patches"], check["variables"]["patches"]);
    assert_eq!(apply["variables"]["rev"], json!(5));
}

// Scenario: Error path — a missing Fact Sheet is not found, not a GraphQL error
#[tokio::test]
async fn error_path_a_missing_fact_sheet_is_not_found() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("query FactSheet("))
        .respond_with(json_reply(fixture("graphql-fact-sheet-missing.json")))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_NOT_FOUND");
    assert!(e.detail.unwrap().starts_with("Not found: Fact sheet"));
}

// Scenario: Edge case — a null lifecycle reads as none
#[tokio::test]
async fn edge_case_a_null_lifecycle_reads_as_none() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    env.fact_sheet_reply().await;
    let fs = env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    assert_eq!(fs.lifecycle, None);
    assert_eq!(fs.relations["relToParent"].len(), 1);
    assert_eq!(fs.relations["relToParent"][0].fs_type, "BusinessCapability");
    assert_eq!(fs.rev, 5);
    assert!(fs.fields["description"].is_string());
}

// Scenario: Error path — a missing bookmark is not found
#[tokio::test]
async fn error_path_a_missing_bookmark_is_not_found() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    let id = "00000000-0000-4000-8000-000000000010";
    Mock::given(method("GET"))
        .and(path(format!("/services/pathfinder/v1/bookmarks/{id}")))
        .respond_with(
            ResponseTemplate::new(404)
                .set_body_raw(fixture("rest-bookmark-missing.json"), "application/json"),
        )
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .bookmark(&BookmarkId(id.into()))
        .await
        .unwrap_err();
    assert_eq!(code(&e), "LEANIX_NOT_FOUND");
}

// Scenario: Error path — a 500 on a bookmark POST is an unknown outcome, sent once
#[tokio::test]
async fn error_path_a_500_on_a_bookmark_post_is_an_unknown_outcome_sent_once() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path("/services/pathfinder/v1/bookmarks"))
        .respond_with(ResponseTemplate::new(500).set_body_raw(
            fixture("rest-bookmark-post-malformed.json"),
            "application/json",
        ))
        .mount(&env.mock)
        .await;
    let mut body = serde_json::Map::new();
    body.insert("name".into(), json!("Landscape copy"));
    let e = env.adapter.create_bookmark(&body).await.unwrap_err();
    assert_eq!(e, WriteError::UnknownOutcome);
    assert_eq!(
        env.requests_to("/services/pathfinder/v1/bookmarks")
            .await
            .len(),
        1
    );
}

// Scenario: Happy path — a patch value is sent as JSON text and a remove has no value
#[test]
fn happy_path_a_patch_value_is_json_text_and_a_remove_has_no_value() {
    let p = Patch::replace_json("/description", &json!({"text": "a"})).unwrap();
    assert_eq!(p.value.as_deref(), Some("{\"text\":\"a\"}"));
    assert_eq!(
        serde_json::to_value(Patch::remove("/description").unwrap()).unwrap(),
        json!({"op": "remove", "path": "/description"})
    );
    let rel = Patch::add_relation(
        &GraphqlName("relToParent".into()),
        1,
        &FactSheetId("00000000-0000-4000-8000-000000000015".into()),
    );
    assert_eq!(
        serde_json::to_value(rel).unwrap(),
        json!({"op": "add", "path": "/relToParent/new_1", "value": "{\"factSheetId\":\"00000000-0000-4000-8000-000000000015\"}"})
    );
    for bad in ["description", "/", "/9x", "/a/b/c/d/e", "/a b"] {
        assert_eq!(
            Patch::remove(bad).unwrap_err().code,
            "LEANIX_ARGUMENT_INVALID",
            "{bad}"
        );
    }
    let big = json!("x".repeat(16 * 1024));
    assert!(Patch::replace_json("/description", &big).is_err());
}

// Scenario: Happy path — paging follows cursors to the end
#[tokio::test]
async fn happy_path_paging_follows_cursors_to_the_end() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    let page = |cursor: &str, more: bool| {
        json!({ "data": { "allFactSheets": {
            "totalCount": 3,
            "pageInfo": { "hasNextPage": more, "endCursor": cursor },
            "edges": [{ "node": { "id": FS_ID, "name": "Ledger", "type": "Application", "rev": 1 } }]
        } } })
        .to_string()
    };
    for (after, reply) in [
        ("\"after\":null", page("c1", true)),
        ("\"after\":\"c1\"", page("c2", true)),
        ("\"after\":\"c2\"", page("c3", false)),
    ] {
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("query FactSheets("))
            .and(body_string_contains(after))
            .respond_with(json_reply(reply))
            .expect(1)
            .mount(&env.mock)
            .await;
    }
    let mut req = FactSheetList {
        fs_type: GraphqlName("Application".into()),
        text: None,
        first: 50,
        after: None,
    };
    let mut nexts = Vec::new();
    for _ in 0..3 {
        let p = env.adapter.fact_sheets(&req).await.unwrap();
        assert_eq!(p.total, 3);
        nexts.push(p.next.clone());
        req.after = p.next;
    }
    assert_eq!(nexts, vec![Some("c1".into()), Some("c2".into()), None]);
}

// Fixture parsing: graphql-all-fact-sheets.json and graphql-fact-sheets-filtered.json.
#[tokio::test]
async fn the_recorded_fact_sheet_lists_parse() {
    for name in [
        "graphql-all-fact-sheets.json",
        "graphql-fact-sheets-filtered.json",
    ] {
        let env = Env::new().await;
        env.connected("PASS-1", 3600, "RENEW-1").await;
        Mock::given(method("POST"))
            .and(path(GRAPHQL))
            .and(body_string_contains("query FactSheets("))
            .respond_with(json_reply(fixture(name)))
            .mount(&env.mock)
            .await;
        let page = env
            .adapter
            .fact_sheets(&FactSheetList {
                fs_type: GraphqlName("BusinessCapability".into()),
                text: Some("  customer ".into()),
                first: 3,
                after: None,
            })
            .await
            .unwrap();
        assert!(!page.items.is_empty(), "{name}");
        let body: Value =
            serde_json::from_slice(&env.requests_to(GRAPHQL).await.pop().unwrap().body).unwrap();
        assert_eq!(
            body["variables"]["filter"]["fullTextSearch"],
            json!("customer")
        );
        assert_eq!(
            body["variables"]["filter"]["facetFilters"][0]["keys"],
            json!(["BusinessCapability"])
        );
    }
}

// Fixture parsing: the bookmarks list, one bookmark and the data model.
#[tokio::test]
async fn the_recorded_bookmarks_and_data_model_parse() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("GET"))
        .and(path("/services/pathfinder/v1/bookmarks"))
        .respond_with(json_reply(fixture("rest-bookmarks-reporting.json")))
        .mount(&env.mock)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/services/pathfinder/v1/bookmarks/00000000-0000-4000-8000-000000000001",
        ))
        .respond_with(json_reply(fixture("rest-bookmark-one.json")))
        .mount(&env.mock)
        .await;
    Mock::given(method("GET"))
        .and(path("/services/pathfinder/v1/models/dataModel"))
        .respond_with(json_reply(fixture("rest-data-model.json")))
        .mount(&env.mock)
        .await;
    let list = env
        .adapter
        .bookmarks(Some(ordin_leanix::BookmarkType::Reporting))
        .await
        .unwrap();
    assert!(!list.is_empty());
    let sent = env.requests_to("/services/pathfinder/v1/bookmarks").await;
    assert_eq!(sent[0].url.query(), Some("bookmarkType=REPORTING"));
    let one = env
        .adapter
        .bookmark(&BookmarkId("00000000-0000-4000-8000-000000000001".into()))
        .await
        .unwrap();
    assert_eq!(one["id"], json!("00000000-0000-4000-8000-000000000001"));
    assert!(env.adapter.data_model().await.unwrap().is_object());
}

// Scenario: Edge case — Retry-After is honoured on a read
#[tokio::test]
async fn edge_case_retry_after_is_honoured_on_a_read() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("query FactSheet("))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "2"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&env.mock)
        .await;
    env.fact_sheet_reply().await;
    let started = Instant::now();
    env.adapter.fact_sheet(&read_with_parent()).await.unwrap();
    assert!(started.elapsed() >= Duration::from_secs(2));
    assert_eq!(env.fact_sheet_requests().await.len(), 2);
}

// Scenario: Error path — a write whose connection drops after sending is not resent
#[tokio::test]
async fn error_path_a_write_whose_connection_drops_after_sending_is_not_resent() {
    let env = Env::new().await;
    env.identity.save_leanix_address(HOST, WS).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&accepted);
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            count.fetch_add(1, Ordering::SeqCst);
            let mut buf = vec![0u8; 65536];
            let _ = tokio::io::AsyncReadExt::read(&mut socket, &mut buf).await;
            tokio::time::sleep(Duration::from_millis(100)).await;
            drop(socket);
        }
    });
    let window = Arc::new(FakeSignInWindow::default());
    window.set_stored(Ok((jwt("PASS-D", T + 3600), jwt("RENEW-D", T + 86_400))));
    let adapter = ordin_leanix::LeanixAdapter::new(ordin_leanix::LeanixAdapterDeps {
        identity: Arc::clone(&env.identity),
        window: window as Arc<dyn ordin_leanix::SignInWindow>,
        http: reqwest::Client::new(),
    })
    .with_base_for_tests(url::Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap())
    .with_clock_for_tests(Arc::clone(&env.clock));
    let e = adapter
        .update_fact_sheet(&FactSheetId(FS_ID.into()), Some(5), &one_patch())
        .await
        .unwrap_err();
    assert_eq!(e, WriteError::UnknownOutcome);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

// Scenario: Happy path — disconnecting removes the window's storage
#[tokio::test]
async fn happy_path_disconnecting_removes_the_windows_storage() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    env.adapter.forget_session().await.unwrap();
    assert_eq!(env.window.clears(), 1);
    let before = env.mock.received_requests().await.unwrap().len();
    let e = env
        .adapter
        .fact_sheet(&read_with_parent())
        .await
        .unwrap_err();
    assert_eq!(
        env.window.read_stored_calls(),
        1,
        "read_stored runs before any request"
    );
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    assert_eq!(env.mock.received_requests().await.unwrap().len(), before);
}

// Error rows not covered above: a write refused before sending, another workspace, a second 401.
#[tokio::test]
async fn error_rows_writes_connect_and_a_second_401() {
    let env = Env::new().await;
    assert_eq!(
        code(&env.adapter.data_model().await.unwrap_err()),
        "LEANIX_NOT_CONNECTED"
    );
    env.connected("PASS-1", 3600, "RENEW-1").await;
    let other = env
        .adapter
        .connect("https://xx-1.leanix.net/OtherWs/")
        .await
        .unwrap_err();
    assert_eq!(code(&other), "LEANIX_ALREADY_CONNECTED");
    assert_eq!(env.window.shown().len(), 1);
    let none = env
        .adapter
        .update_fact_sheet(&FactSheetId(FS_ID.into()), None, &[])
        .await
        .unwrap_err();
    assert!(matches!(none, WriteError::Refused(ref e) if e.code == "LEANIX_ARGUMENT_INVALID"));
    let mut with_id = serde_json::Map::new();
    with_id.insert("id".into(), json!("x"));
    assert!(matches!(
        env.adapter.create_bookmark(&with_id).await,
        Err(WriteError::Refused(_))
    ));
    let bad_name = env
        .adapter
        .create_fact_sheet(&GraphqlName("Application".into()), "a\u{7}b", &one_patch())
        .await
        .unwrap_err();
    assert!(matches!(bad_name, WriteError::Refused(_)));
    env.renewal_answers("PASS-2", 3600, "RENEW-2").await;
    Mock::given(method("GET"))
        .and(path("/services/pathfinder/v1/models/dataModel"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&env.mock)
        .await;
    let e = env.adapter.data_model().await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_SIGN_IN_NEEDED");
    assert_eq!(
        env.requests_to(RENEWAL).await.len(),
        1,
        "one renewal between the two 401s"
    );
    assert!(
        env.identity.leanix_access().await.is_err(),
        "report_refused after the second 401"
    );
}

// A create travels with its type as a variable, never a literal (SA-LX-11), and a 200 apply reply
// with GraphQL errors and no data is a refusal.
#[tokio::test]
async fn a_create_sends_the_type_as_a_variable_and_a_refusal_is_refused() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("mutation CreateFactSheet"))
        .respond_with(json_reply(fixture("graphql-refused-create.json")))
        .mount(&env.mock)
        .await;
    let e = env
        .adapter
        .create_fact_sheet(&GraphqlName("Application".into()), "Ledger", &one_patch())
        .await
        .unwrap_err();
    assert!(matches!(e, WriteError::Refused(ref r) if r.code == "LEANIX_GRAPHQL_ERROR"));
    let body: Value =
        serde_json::from_slice(&env.requests_to(GRAPHQL).await.pop().unwrap().body).unwrap();
    assert_eq!(
        body["variables"]["input"],
        json!({"name": "Ledger", "type": "Application"})
    );
    assert!(!body["query"].as_str().unwrap().contains("Application"));
}

// A create may carry no patches (LeanixAdapter.md §6.7, plan 45 FU-007): it is sent with an empty
// list, while an update with none is still refused before sending (see above).
#[tokio::test]
async fn a_create_with_no_patches_is_sent_with_an_empty_list() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("mutation CreateFactSheet"))
        .respond_with(json_reply(
            json!({"data": {"createFactSheet": {"factSheet": {
                "id": FS_ID, "name": "Ledger", "type": "Application", "rev": 1
            }}}})
            .to_string(),
        ))
        .mount(&env.mock)
        .await;
    let made = env
        .adapter
        .create_fact_sheet(&GraphqlName("Application".into()), "Ledger", &[])
        .await
        .unwrap();
    assert_eq!(made.name, "Ledger");
    let body: Value =
        serde_json::from_slice(&env.requests_to(GRAPHQL).await.pop().unwrap().body).unwrap();
    assert_eq!(body["variables"]["patches"], json!([]));
}

fn name(n: &str) -> GraphqlName {
    GraphqlName(n.into())
}

fn components() -> BulkRelation {
    BulkRelation {
        name: name("relApplicationToITComponent"),
        fields: vec![name("description")],
    }
}

fn bulk_read() -> BulkRead {
    BulkRead {
        fs_type: name("Application"),
        ids: None,
        fields: vec![name("description"), name("businessCriticality")],
        relations: vec![components()],
        lifecycle: true,
        relation_dates: true,
        first: 500,
        after: None,
    }
}

async fn bulk_answers(env: &Env, reply: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(GRAPHQL))
        .and(body_string_contains("query Bulk"))
        .respond_with(reply)
        .mount(&env.mock)
        .await;
}

async fn bulk_requests(env: &Env) -> Vec<Value> {
    env.requests_to(GRAPHQL)
        .await
        .iter()
        .map(|r| serde_json::from_slice::<Value>(&r.body).unwrap())
        .filter(|b| b["query"].as_str().unwrap().starts_with("query Bulk"))
        .collect()
}

// Scenario: Happy path — a page with relations (LXA-BR)
// Scenario: Edge case — a phase without a date (LXA-BR)
#[tokio::test]
async fn happy_path_a_page_with_relations() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    bulk_answers(&env, json_reply(fixture("graphql-bulk-page.json"))).await;
    let page = env.adapter.bulk_page(&bulk_read()).await.unwrap();
    assert_eq!((page.total, page.next, page.items.len()), (2, None, 2));
    let billing = &page.items[0];
    assert_eq!(
        billing.fields["businessCriticality"],
        json!("missionCritical")
    );
    let list = &billing.relations["relApplicationToITComponent"];
    assert_eq!(list.total, 3);
    let ends: Vec<_> = list
        .ends
        .iter()
        .map(|e| (&e.relation_id[34..], &e.target.0[34..]))
        .collect();
    assert_eq!(ends, [("d1", "e1"), ("d2", "e2"), ("d3", "e3")]);
    assert_eq!(list.ends[0].fields["description"], "Stores the invoices.");
    let day = |s: &str| Some(s.parse::<chrono::NaiveDate>().unwrap());
    assert_eq!(list.ends[0].active_from, day("2024-06-01"));
    assert_eq!(list.ends[1].active_until, day("2027-01-31"));
    assert_eq!(list.ends[2].active_from, None, "a text that is not a date");
    let phases = billing.lifecycle.as_ref().unwrap();
    assert_eq!(
        (phases[0].phase, phases[0].start_date),
        (PhaseName::Plan, None)
    );
    assert_eq!(phases[1].start_date, day("2024-06-01"));
    assert!(page.items[1].lifecycle.is_none());
}

// Scenario: Edge case — by id (LXA-BR)
#[tokio::test]
async fn edge_case_a_page_by_id() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    bulk_answers(&env, json_reply(fixture("graphql-bulk-page.json"))).await;
    let ids = ["c1", "c2"].map(|n| format!("00000000-0000-4000-8000-0000000000{n}"));
    let req = BulkRead {
        ids: Some(ids.iter().cloned().map(FactSheetId).collect()),
        ..bulk_read()
    };
    env.adapter.bulk_page(&req).await.unwrap();
    let sent = &bulk_requests(&env).await[0]["variables"];
    assert_eq!(
        sent["filter"]["facetFilters"][0]["keys"],
        json!(["Application"])
    );
    assert_eq!(sent["filter"]["ids"], json!(ids));
    assert_eq!(sent["first"], json!(500));
}

// LXA-BR-2: the list of one relation, whole.
#[tokio::test]
async fn happy_path_one_relation_list() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    bulk_answers(&env, json_reply(fixture("graphql-bulk-relation.json"))).await;
    let id = FactSheetId(FS_ID.into());
    let list = env
        .adapter
        .bulk_relation(&id, &name("Application"), &components(), false, 120)
        .await
        .unwrap();
    assert_eq!((list.total, list.ends.len()), (2, 2));
    let sent = &bulk_requests(&env).await[0];
    assert_eq!(sent["variables"], json!({ "id": FS_ID, "first": 120 }));
    assert_eq!(
        sent["query"],
        "query BulkRelation($id: ID!, $first: Int!) { factSheet(id: $id) { ... on Application { relApplicationToITComponent(first: $first) { totalCount edges { node { id description factSheet { id } } } } } } }"
    );
}

// Scenario: Error path — over the limit (LXA-BR)
#[tokio::test]
async fn error_path_a_page_over_the_limit() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    bulk_answers(&env, json_reply(" ".repeat(8 * 1024 * 1024 + 1))).await;
    let e = env.adapter.bulk_page(&bulk_read()).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_TOO_LARGE");
    assert_eq!(bulk_requests(&env).await.len(), 1);
}

// Scenario: Error path — a page of 501 (LXA-BR), and every other argument outside its limit
#[tokio::test]
async fn error_path_bulk_arguments_outside_their_limits() {
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    let id = || FactSheetId(FS_ID.into());
    let wrong: Vec<fn(&mut BulkRead)> = vec![
        |r| r.first = 501,
        |r| r.first = 0,
        |r| r.after = Some(String::new()),
        |r| r.ids = Some(Vec::new()),
        |r| r.ids = Some(vec![FactSheetId(FS_ID.into()); 501]),
        |r| r.ids = Some(vec![FactSheetId("x".into())]),
        |r| r.fields = vec![GraphqlName("a".into()); 31],
        |r| r.relations = vec![components(); 13],
        |r| r.relations[0].fields = vec![GraphqlName("a".into()); 6],
    ];
    for (n, change) in wrong.iter().enumerate() {
        let mut req = bulk_read();
        change(&mut req);
        let e = env.adapter.bulk_page(&req).await.unwrap_err();
        assert_eq!(code(&e), "LEANIX_ARGUMENT_INVALID", "argument {n}");
    }
    for first in [0, 10_001] {
        let e = env
            .adapter
            .bulk_relation(&id(), &name("Application"), &components(), false, first)
            .await
            .unwrap_err();
        assert_eq!(code(&e), "LEANIX_ARGUMENT_INVALID");
    }
    assert!(bulk_requests(&env).await.is_empty());
}

// LXA-BR-3: a reply without what the reader needs, and a refused query.
#[tokio::test]
async fn error_path_a_bulk_reply_that_cannot_be_used() {
    let whole: Value = serde_json::from_str(&fixture("graphql-bulk-page.json")).unwrap();
    let node = "/data/allFactSheets/edges/0/node";
    let list = format!("{node}/relApplicationToITComponent");
    for (at, key) in [
        (node.to_owned(), "id"),
        (node.to_owned(), "name"),
        (node.to_owned(), "type"),
        (list.clone(), "totalCount"),
        (format!("{list}/edges/0/node"), "id"),
        (format!("{list}/edges/0/node/factSheet"), "id"),
    ] {
        let env = Env::new().await;
        env.connected("PASS-1", 3600, "RENEW-1").await;
        let mut reply = whole.clone();
        reply
            .pointer_mut(&at)
            .and_then(Value::as_object_mut)
            .unwrap()
            .remove(key);
        bulk_answers(&env, json_reply(reply.to_string())).await;
        let e = env.adapter.bulk_page(&bulk_read()).await.unwrap_err();
        assert_eq!(code(&e), "LEANIX_RESPONSE_INVALID", "{at} without {key}");
    }
    let env = Env::new().await;
    env.connected("PASS-1", 3600, "RENEW-1").await;
    let refused = json!({ "errors": [{ "message": "Field 'activeFrom' is undefined" }] });
    bulk_answers(&env, json_reply(refused.to_string())).await;
    let e = env.adapter.bulk_page(&bulk_read()).await.unwrap_err();
    assert_eq!(code(&e), "LEANIX_GRAPHQL_ERROR");
}
