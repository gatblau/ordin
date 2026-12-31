//! C3 — Auth & Scope: the single security boundary of `memory`.
//!
//! The host authenticates each call through a [`CallerAuthenticator`] it supplies, which yields the
//! authenticated [`ScopeContext`] — the only trusted source of caller identity (tenant, user, teams)
//! and per-operation permission; the request body is never trusted (ADR-001, ADR-011). This module
//! owns the per-operation authorisation check and re-exports the [`can_read`] read-filter predicate
//! from the shared types.

mod caller;

pub use caller::CallerAuthenticator;

use crate::types::scope::ScopeContext;

// Re-export the read-filter predicate and the scope types this component derives, so callers and
// tests use them through `memory::auth` exactly as the C3 spec's Public Interface declares.
pub use crate::types::scope::{can_read, ScopeRef};

/// Per-operation kinds an authenticated caller may be permitted to perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Read,
    Write,
    Forget,
}

/// Errors at the auth boundary. C8 maps each onto `AppError` + a registry code.
#[derive(thiserror::Error, Debug)]
pub enum AuthError {
    /// No bearer token, or the Authorization header is absent/malformed.
    /// -> AppError::Unauthenticated(Missing) -> 401 AUTH_MISSING_TOKEN
    #[error("missing bearer token")]
    MissingToken,
    /// Token present but failed validation (signature, iss, aud, exp/nbf, unknown kid after refresh,
    /// missing/empty required claim, malformed JWT). The String is an operator-facing reason that
    /// never contains token bytes or claim values.
    /// -> AppError::Unauthenticated(Invalid) -> 401 AUTH_INVALID_TOKEN
    #[error("invalid token: {0}")]
    InvalidToken(String),
    /// Authenticated but lacks the required operation scope.
    /// -> AppError::InsufficientScope -> 403 AUTH_INSUFFICIENT_SCOPE
    #[error("insufficient scope: requires {0:?}")]
    InsufficientScope(Op),
}

/// Pure authorisation check. `Ok(())` if the context permits `op`, else
/// `Err(AuthError::InsufficientScope(op))`. No I/O, no logging side effects. The Service applies it to
/// whatever context its `CallerAuthenticator` returned.
pub(crate) fn authorise(ctx: &ScopeContext, op: Op) -> Result<(), AuthError> {
    let permitted = match op {
        Op::Read => ctx.allowed_ops.read,
        Op::Write => ctx.allowed_ops.write,
        Op::Forget => ctx.allowed_ops.forget,
    };
    if permitted {
        Ok(())
    } else {
        Err(AuthError::InsufficientScope(op))
    }
}
