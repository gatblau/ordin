//! KS-SUB-1 to KS-SUB-4: a new page with no folder is filed by subject.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ordin_types::domain::places::KnowledgeAuthor;
use ordin_types::WorkspaceId;

use super::rig::Rig;
use crate::subject::KnowledgeAsk;

/// Answers in order; with none left, the verb is not offered. Keeps each input asked.
#[derive(Default)]
struct Asker {
    answers: Mutex<VecDeque<Result<String, String>>>,
    inputs: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl KnowledgeAsk for Asker {
    async fn ask_once(
        &self,
        _workspace_id: WorkspaceId,
        _instructions: String,
        input: String,
        _max_answer_chars: u32,
        _within: Duration,
    ) -> Result<String, String> {
        self.inputs.lock().unwrap().push(input);
        self.answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("RA_VERB_NOT_OFFERED".to_owned()))
    }
}

fn asking(rig: &Rig, answers: &[Result<&str, &str>]) -> Arc<Asker> {
    let asker = Arc::new(Asker::default());
    {
        let mut queue = asker.answers.lock().unwrap();
        for a in answers {
            queue.push_back(a.map(str::to_owned).map_err(str::to_owned));
        }
    }
    rig.svc.set_asker(asker.clone());
    asker
}

// Scenario: Happy path — a page about budgets (KS-SUB-2)
// spec: ordin-desktop/components/KnowledgeService#KS-SUB-2
// spec: ordin-desktop/components/KnowledgeService#KS-SUB-4
#[tokio::test]
async fn happy_path_a_page_about_budgets() {
    let rig = Rig::desktop().await;
    let mut req = rig.req("Rates", "Body.", Vec::new());
    req.folder = Some("Finance".to_owned());
    rig.svc
        .write_page(KnowledgeAuthor::Person, req)
        .await
        .unwrap();
    let asker = asking(
        &rig,
        &[Ok(r#"{"category":"finance","sub_category":"Budgets"}"#)],
    );
    let id = rig.write("2027 budget", "The budget for 2027.").await;
    assert_eq!(
        rig.row(id).await.relative_path,
        "knowledge/Finance/Budgets/2027 budget.md"
    );
    let input = asker.inputs.lock().unwrap()[0].clone();
    assert!(input.starts_with("TITLE: 2027 budget\nTEXT:\nThe budget for 2027.\n"));
    assert!(input.contains("FOLDERS:\nFinance\n"), "{input}");
}

// Scenario: Edge — the caller's folder wins (KS-SUB-1)
// spec: ordin-desktop/components/KnowledgeService#KS-SUB-1
#[tokio::test]
async fn edge_the_callers_folder_wins() {
    let rig = Rig::desktop().await;
    let asker = asking(&rig, &[Ok(r#"{"category":"Finance"}"#)]);
    let mut req = rig.req("Rates", "Body.", Vec::new());
    req.folder = Some("suppliers".to_owned());
    let id = rig
        .svc
        .write_page(KnowledgeAuthor::Person, req)
        .await
        .unwrap();
    assert_eq!(
        rig.row(id).await.relative_path,
        "knowledge/suppliers/Rates.md"
    );
    assert!(asker.inputs.lock().unwrap().is_empty(), "no question asked");
}

// Scenario: Error — no answer (KS-SUB-3)
// spec: ordin-desktop/components/KnowledgeService#KS-SUB-3
#[tokio::test]
async fn error_no_answer_files_to_unsorted() {
    for (n, answer) in [
        Err("RA_DEADLINE"),
        Err("RA_SIGNED_OUT"),
        Ok("not json"),
        Ok(r#"{"category":"reports"}"#),
    ]
    .into_iter()
    .enumerate()
    {
        let rig = Rig::desktop().await;
        asking(&rig, &[answer]);
        let title = format!("Notes {n}");
        let id = rig.write(&title, "Body.").await;
        assert_eq!(
            rig.row(id).await.relative_path,
            format!("knowledge/Unsorted/{title}.md"),
            "{answer:?}"
        );
    }
}

// A replaced page keeps its place: no question is asked (KS-SUB-1).
#[tokio::test]
async fn edge_a_replaced_page_is_not_asked_about() {
    let rig = Rig::desktop().await;
    let id = rig.write("Glossary", "Body.").await;
    let asker = asking(&rig, &[Ok(r#"{"category":"Finance"}"#)]);
    let mut req = rig.req("Glossary", "New body.", Vec::new());
    req.page_id = Some(id);
    rig.svc
        .write_page(KnowledgeAuthor::Person, req)
        .await
        .unwrap();
    assert!(asker.inputs.lock().unwrap().is_empty());
    assert_eq!(rig.row(id).await.relative_path, "knowledge/Glossary.md");
}
