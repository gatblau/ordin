//! The Team Knowledge Server's two seams (TeamKnowledgeServer.md TKN-BD-1, TKN-BD-7): its sources'
//! tokens in Identity's store, and its answers as the Remote API sends them.

use std::sync::{Arc, Weak};

use ordin_identity::{IdentityService, SecretString};
use ordin_remote_api::{KnowledgeEvents, TeamKnowledge};
use ordin_service_api::CallOrigin;
use ordin_team_knowledge_server::{SourceTokens, TeamKnowledgeServer};
use ordin_types::error::CodedError;
use ordin_types::wire::knowledge_query::KnowledgeQueryRequest;
use ordin_types::TeamId;
use zeroize::Zeroizing;

pub struct IdentityTokens(pub Arc<IdentityService>);

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-1
#[async_trait::async_trait]
impl SourceTokens for IdentityTokens {
    async fn token(&self, name: &str) -> Result<Option<Zeroizing<String>>, &'static str> {
        let held = self.0.source_token(name).await.map_err(|e| e.code())?;
        Ok(held.map(|token| Zeroizing::new(token.expose().to_owned())))
    }

    async fn put(&self, name: &str, token: Zeroizing<String>) -> Result<(), &'static str> {
        self.0
            .save_source_token(name, SecretString::new(token.to_string()))
            .await
            .map_err(|e| e.code())
    }

    async fn remove(&self, name: &str) -> Result<(), &'static str> {
        self.0.remove_source_token(name).await.map_err(|e| e.code())
    }
}

/// Held weakly: the Team Knowledge Server reaches the Remote API through the Team Server.
pub struct Answers(pub Weak<TeamKnowledgeServer>);

// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-7
#[async_trait::async_trait]
impl TeamKnowledge for Answers {
    async fn query(
        &self,
        team: TeamId,
        origin: &CallOrigin,
        request: KnowledgeQueryRequest,
    ) -> Result<KnowledgeEvents, &'static str> {
        let server = self.0.upgrade().ok_or("TSRV_STORE")?;
        let mut events = server
            .ask(team, origin, request)
            .await
            .map_err(|e| e.code())?;
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                let Ok(json) = serde_json::to_string(&event) else {
                    return;
                };
                if tx.send((event.name(), json)).await.is_err() {
                    return;
                }
            }
        });
        Ok(rx)
    }
}
