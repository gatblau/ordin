//! The caller-authentication seam of the Service layer (C9).
//!
//! `Service` authenticates every call through this trait. The embedding host supplies the source of
//! [`ScopeContext`] — for instance one that maps a per-call in-process bearer to a context the host
//! built itself. The library carries no implementation of its own: the OIDC validator left with the
//! standalone service.
//!
//! The contract: an empty bearer is `AuthError::MissingToken`, an unrecognised or invalid bearer is
//! `AuthError::InvalidToken`, and the returned context carries `correlation_id`. Authorisation of the
//! operation class stays in the Service; an implementation never returns
//! `AuthError::InsufficientScope`.

use async_trait::async_trait;

use crate::auth::AuthError;
use crate::types::scope::ScopeContext;

/// Turns a raw bearer value into the authenticated [`ScopeContext`] of the call. The only trusted
/// source of caller identity the Service consults; a request body never supplies scope.
#[async_trait]
pub trait CallerAuthenticator: Send + Sync {
    async fn validate(&self, bearer: &str, correlation_id: &str)
        -> Result<ScopeContext, AuthError>;
}
