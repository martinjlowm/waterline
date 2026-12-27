//! The decisions of Waterline, each proved against its specification by Verus.
//!
//! Every public function accepts every input. Callers outside this crate are not
//! verified, so a precondition here would be a promise that nobody checks.

// `vstd` has no specification for `Ord::clamp`, so Verus cannot reason about a call to it.
#![allow(clippy::manual_clamp)]

pub mod chunks;
pub mod reconcile;
pub mod revisions;
pub mod schedule;
