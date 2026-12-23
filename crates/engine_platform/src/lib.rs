//! Fills the platform gaps that Bevy leaves open.
//!
//! This is the only library crate where `cfg(target_*)` and `unsafe` are allowed.

#![allow(
    unsafe_code,
    reason = "native calls live here so that no other crate needs them"
)]

pub mod gpu;
