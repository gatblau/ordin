//! Transport-neutral pieces of the former HTTP edge that the Service still uses.
//!
//! The HTTP edge, its routes and its middleware were removed with the standalone service; only the
//! per-caller rate limiter remains.

pub mod ratelimit;
