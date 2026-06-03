//! praxsim-core — ordinal Crusoe, designated-gold spot, and time-market kernels.
//!
//! Implementation specs: `impl-01.md`, `impl-02.md`, and `impl-03.md`
//! (in the parent directory).
//! Pure std only; no external crates; ordinal ranks and integer quantities only.

pub mod agent;
pub mod agio;
pub mod bank;
pub mod bundle;
pub mod cantillon;
pub mod capital;
pub mod expect;
pub mod factor;
pub mod good;
pub mod issuer;
pub mod ledger;
pub mod market;
pub mod metrics;
pub mod money;
pub mod project;
pub mod purpose;
pub mod record;
pub mod report;
pub mod rng;
pub mod scenario;
pub mod shadow;
pub mod sim;
pub mod society;
pub mod timemarket;
