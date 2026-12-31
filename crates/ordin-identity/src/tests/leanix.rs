//! ID-LX-5 to ID-LX-8: the LeanIX address, kept with no secret (one test per Gherkin scenario, plus
//! the error rows and the unchanged methods).

use ordin_types::domain::identity::CredentialKind;

use super::harness::{code_of, Harness, Setup};
use crate::config::Program;

const HOST: &str = "xx-1.leanix.net";
const WS: &str = "AcmeWs";

// Scenario: Happy path — an address is kept with no secret and read back
// spec: ordin-desktop/components/IdentityAndCredentials#ID-LX-5
#[tokio::test]
async fn happy_path_an_address_is_kept_with_no_secret_and_read_back() {
    let h = Harness::new().await;
    let puts_before = h.keychain.puts.load(std::sync::atomic::Ordering::SeqCst);
    let credential = h.service.save_leanix_address(HOST, WS).await.unwrap();
    assert_eq!(
        h.keychain.puts.load(std::sync::atomic::Ordering::SeqCst),
        puts_before,
        "nothing written to the keychain"
    );
    assert_eq!(credential.kind, CredentialKind::Leanix);
    assert_eq!(credential.account_label, "xx-1.leanix.net/AcmeWs");
    let access = h.service.leanix_access().await.unwrap().unwrap();
    assert_eq!(access.host, HOST);
    assert_eq!(access.workspace, WS);
    assert_eq!(access.credential_id, credential.id);
    assert!(
        h.secret_names().await.is_empty(),
        "the secret store holds no item for the credential"
    );
    let again = h.restarted().await;
    let after = again.leanix_access().await.unwrap().unwrap();
    assert_eq!(after.host, HOST);
    let listed = again.list().await.unwrap();
    assert_eq!(listed.len(), 1);
}

// Scenario: Edge case — a second workspace is refused
#[tokio::test]
async fn edge_case_a_second_workspace_is_refused() {
    let h = Harness::new().await;
    h.service.save_leanix_address(HOST, WS).await.unwrap();
    assert_eq!(
        code_of(h.service.save_leanix_address(HOST, "OtherWs").await),
        "CRED_DUPLICATE"
    );
    assert_eq!(
        h.service.leanix_access().await.unwrap().unwrap().workspace,
        WS
    );
}

// Scenario: Error path — needing sign-in, then signing in again
#[tokio::test]
async fn error_path_needing_sign_in_then_signing_in_again() {
    let h = Harness::new().await;
    let first = h.service.save_leanix_address(HOST, WS).await.unwrap();
    h.service
        .report_refused(first.id, "LEANIX_SIGN_IN_NEEDED")
        .await
        .unwrap();
    assert_eq!(
        code_of(h.service.leanix_access().await),
        "CRED_SIGN_IN_REQUIRED"
    );
    let kept = h.service.leanix_address().await.unwrap().unwrap();
    assert_eq!((kept.host.as_str(), kept.workspace.as_str()), (HOST, WS));
    let again = h.service.save_leanix_address(HOST, WS).await.unwrap();
    assert_eq!(again.id, first.id, "the same row is updated in place");
    assert_eq!(h.service.leanix_access().await.unwrap().unwrap().host, HOST);
    // The mark is cleared in the table too: a restart reads the address as active.
    assert!(h.restarted().await.leanix_access().await.unwrap().is_some());
}

#[tokio::test]
async fn no_credential_answers_none() {
    let h = Harness::new().await;
    assert!(h.service.leanix_access().await.unwrap().is_none());
    assert!(h.service.leanix_address().await.unwrap().is_none());
}

// Error rows: another program; a host or workspace outside its pattern.
#[tokio::test]
async fn error_rows_program_and_patterns() {
    let server = Harness::with(Setup {
        program: Program::PersonalServer,
        browser: false,
        ..Setup::default()
    })
    .await;
    assert_eq!(
        code_of(server.service.save_leanix_address(HOST, WS).await),
        "CRED_FLOW_NOT_OFFERED"
    );
    let h = Harness::new().await;
    for (host, ws) in [
        ("xx-1.example.com", WS),
        ("XX-1.leanix.net", WS),
        (".leanix.net", WS),
        ("-x.leanix.net", WS),
        (HOST, ""),
        (HOST, "_Acme"),
        (HOST, "Acme Ws"),
        (HOST, &"a".repeat(65)),
    ] {
        assert_eq!(
            code_of(h.service.save_leanix_address(host, ws).await),
            "CRED_URL_INVALID",
            "{host} {ws}"
        );
    }
    assert!(h.service.leanix_address().await.unwrap().is_none());
}

// ID-LX-7 and ID-LX-8: refresh_due skips the row; sign_out removes it and deletes no secret.
#[tokio::test]
async fn refresh_skips_and_sign_out_removes_the_leanix_credential() {
    let h = Harness::new().await;
    let credential = h.service.save_leanix_address(HOST, WS).await.unwrap();
    let report = h.service.refresh_due().await.unwrap();
    assert_eq!(report.refreshed, 0);
    assert!(report.needs_sign_in.is_empty());
    assert!(report.unreachable.is_empty());
    h.service.sign_out(credential.id).await.unwrap();
    assert!(h.service.leanix_address().await.unwrap().is_none());
    assert!(h.service.list().await.unwrap().is_empty());
    // A new address may be kept after signing out.
    h.service
        .save_leanix_address(HOST, "OtherWs")
        .await
        .unwrap();
}
