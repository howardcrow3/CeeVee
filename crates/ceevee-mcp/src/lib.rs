//! A local MCP (Model Context Protocol) server. AI apps on this computer, such as Claude Desktop
//! or Claude Code, can read your jobs, applications, companies and profile, and can *propose*
//! changes. A proposal waits in the approvals queue; nothing an outside app asks for changes
//! your data until you approve it in CeeVee.
//!
//! The server listens on the loopback address only, needs a secret token and refuses browsers.
//! It is on by default; the person can turn it off in Settings.

mod rpc;
mod server;
pub mod stdio;
mod tools;

pub use server::{generate_token, Mcp, FIRST_PORT, PORT_COUNT};
pub use tools::{
    apply_add_application_proposal, apply_dismiss_job_type_proposal, apply_dismiss_jobs_proposal,
    apply_keep_found_jobs_proposal, apply_move_to_network_proposal, apply_plan_proposal,
    apply_profile_proposal, apply_proposal, apply_title_proposal,
};

/// The setting that holds whether the server is on (`"1"`), and the one that holds the token.
pub const SETTING_ENABLED: &str = "mcp.enabled";
pub const SETTING_TOKEN: &str = "mcp.token";
/// The proposal kind a change from an outside AI app is queued as.
pub const PROPOSAL_KIND: &str = "mcp_status";
/// Proposal kinds the app itself carries out once approved (they need the network and the AI).
pub const KIND_ADD_JOB: &str = "mcp_add_job";
pub const KIND_RUN_SEARCH: &str = "mcp_run_search";
/// A change to an application's deadline, follow-up date or excitement.
pub const KIND_APPLICATION_PLAN: &str = "mcp_plan";
/// Additions and edits to the profile: contact details, skills, jobs and schools.
pub const KIND_PROFILE_CHANGE: &str = "mcp_profile";
pub const KIND_WATCH_COMPANY: &str = "mcp_watch_company";
/// A list of jobs to import: the app checks the links and adds the live ones once approved.
pub const KIND_IMPORT_JOBS: &str = "mcp_import_jobs";
pub const KIND_ADD_APPLICATION: &str = "mcp_add_application";
pub const KIND_APPLICATION_TITLE: &str = "mcp_title";
pub const KIND_DISMISS_JOBS: &str = "mcp_dismiss_jobs";
/// Keep every job CeeVee found in the person's mail that still waits for a decision.
pub const KIND_KEEP_FOUND_JOBS: &str = "mcp_keep_found_jobs";
/// Move a mail-made application to Network as a recruiter.
pub const KIND_MOVE_TO_NETWORK: &str = "mcp_move_to_network";
/// Stop suggesting a job type.
pub const KIND_DISMISS_JOB_TYPE: &str = "mcp_dismiss_job_type";

#[cfg(test)]
mod tests;
