//! CtrlRoom engine.
//!
//! The work is split into the phases from the specification:
//! - [`inventory`]: Phase A, read the Plugin database (never writes).
//! - [`classify`]: automatic identification from local evidence.
//! - [`plan`]: Phases B and C, proposed folders, safety checks and preview.
//! - [`backup`]: Phase D, complete verified backups.
//! - [`txn`]: Phases E to H, staging, commit, validation, rollback and recovery.

pub mod art;
pub mod backup;
pub mod classify;
pub mod daw;
pub mod detect;
pub mod duplicates;
pub mod engine;
pub mod env;
pub mod fst;
pub mod inventory;
pub mod lookup;
pub mod model;
pub mod nfo;
pub mod plugin_files;
pub mod reason;
pub mod plan;
pub mod protools;
pub mod store;
pub mod synth;
pub mod txn;
pub mod usage;
pub mod util;

pub use engine::Engine;
