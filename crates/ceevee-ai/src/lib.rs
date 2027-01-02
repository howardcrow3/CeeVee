//! AI: model catalog, hardware check, resumable model downloads, and the optional Turtle AI
//! cloud backend ([`cloud`]).
//! The llama.cpp runtime, tasks and grammars arrive in later PRs
//! (docs/TECHNICAL_PLAN.md, section 5).

pub mod backend;
pub mod catalog;
pub mod cloud;
pub mod download;
pub mod eval;
pub mod formfill;
pub mod grammar;
pub mod hardware;
#[cfg(feature = "llama")]
pub mod llama;
pub mod shared;
pub mod task;
pub mod think;
pub mod validate;
pub mod worker;

pub use backend::{GenerateRequest, LlmBackend};
pub use catalog::{Catalog, ModelEntry, Role};
pub use task::{TaskOutput, TaskSpec};
pub use worker::{CancelHandle, Job, ModelWorker, Priority};
