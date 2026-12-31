//! Reading the passes (Internal Logic §5 step 5): shape, and the pass's `exp`. No signature check:
//! LeanIX checks the pass; the adapter only reads when it ends.

use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;

use crate::PASS_BYTES;

/// 1–`PASS_BYTES` bytes and three non-empty `.`-separated segments.
pub(crate) fn shape_ok(token: &str) -> bool {
    if token.is_empty() || token.len() > PASS_BYTES {
        return false;
    }
    let parts: Vec<&str> = token.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty())
}

/// The pass's `exp` in seconds since the epoch; None when the shape or the claim is unreadable.
pub(crate) fn exp_of(token: &str) -> Option<i64> {
    if !shape_ok(token) {
        return None;
    }
    let middle = token.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(middle)
        .or_else(|_| URL_SAFE.decode(middle))
        .ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let exp = claims.as_object()?.get("exp")?;
    exp.as_i64().or_else(|| exp.as_f64().map(|f| f as i64))
}
