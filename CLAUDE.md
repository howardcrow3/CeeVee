# CeeVee: notes for contributors and AI agents

## Keep the MCP server current

CeeVee runs a local MCP server (`crates/ceevee-mcp`, see `docs/MCP.md`) so outside AI apps can read
and propose changes to the person's job search. Howard's rule: **update it as we add features.**

When you add or change a Tauri command (an entry in `collect_commands!` in
`apps/desktop/src-tauri/src/lib.rs`) or a feature that holds job-search data:

1. Decide if an outside AI app should reach it. Reading usually yes. Anything that changes data
   must only be a *proposal* in the approvals queue, never a direct change.
2. Add or update the tool in `crates/ceevee-mcp/src/tools.rs`, with a test in `src/tests.rs`.
3. Record the decision in `crates/ceevee-mcp/coverage.json`: `{"tool": "<name>"}` or
   `{"exempt": "<why not>"}`. The test `every_app_command_has_a_tool_or_a_reason` fails
   until every command has one, so a new command cannot slip through.
4. Never expose license, settings changes, browser-extension pairing, or anything on the
   never-list in `ceevee-agent/src/policy.rs`.

Entries whose reason starts with "TODO tool" are the backlog of tools still to build.
