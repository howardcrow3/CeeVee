//! Agent harness: loop, tool registry, policy, approvals, memory, scheduler.
//!
//! So far: the scheduler, notification settings, the tool registry and the policy engine.
//! The loop, approvals queue and memory land in the following PRs
//! (see docs/TECHNICAL_PLAN.md, section 6).

pub mod apply_prep;
pub mod approvals;
pub mod batch;
pub mod batch_run;
pub mod batch_view;
pub mod builtin;
pub mod chat_history;
pub mod interview_guide;
pub mod notifications;
pub mod policy;
pub mod power;
pub mod runner;
pub mod scheduler;
pub mod tools;
