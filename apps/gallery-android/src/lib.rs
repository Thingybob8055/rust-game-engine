//! The native library that the Android app loads.
//!
//! `#[bevy_main]` on [`gallery::main`] exports `android_main`, which `GameActivity` calls.
//! Linking the gallery into this `cdylib` is therefore all the Rust code the app needs.

pub use gallery::main;
