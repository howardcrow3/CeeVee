# Local MCP server

CeeVee can run a local [MCP](https://modelcontextprotocol.io) server so AI apps on the same
computer (Claude Code, Claude Desktop, others) can use the person's job search.

- **On by default**, which is safe because of the next rule. Turn it off in Settings, Claude & ChatGPT.
- **Local only.** Listens on `127.0.0.1` (ports 47841 to 47850), refuses requests that carry a
  browser `Origin`, and needs `Authorization: Bearer <secret>`. The secret can be reset.
- **Transport:** MCP Streamable HTTP, one JSON reply per POST to `/mcp`. Stdio mode for Claude Desktop: `CeeVee --mcp-stdio <connection file>` is a go-between that passes each line to the running server (the app writes `mcp/connection.json` in its data folder while the server is on). Settings shows the config to paste. Not yet tested by hand on Windows, where the app is a windowed program.
- **Read tools:** `list_jobs`, `get_job`, `list_applications`, `get_application`,
  `list_companies`, `list_job_boards`, `plan_job_board` (how a site would be followed; changes nothing), `get_profile` (profile, plus which documents use each part), `list_documents`, `get_document`, `list_job_types`,
  `export_applications_csv`, `list_due_applications`, `list_batch` (states only, never the answers).
- **Write tools are proposals:** `propose_add_job` (a link), `propose_watch_company`, `propose_import_jobs` (a CSV of job listings; once approved CeeVee checks every link and adds only the jobs still posted), `propose_keep_all_found_jobs` (keep every job CeeVee found in the mail that still waits for a decision), `propose_move_to_network` (an application CeeVee made from mail that is really a headhunter or search firm moves to Network), `propose_run_search`, `propose_application_status`, `propose_application_plan` (deadline, follow-up date, stars; only the fields sent change) and `propose_profile_change` (contact details, skills, jobs and schools to add).
- **Every write tool is a proposal.** `propose_application_status` adds an `mcp_status` item to the
  approvals queue. The person approves it in CeeVee; only then does it run (as cause `agent`). The
  `application.status` policy set to Off blocks it.

- **Mail stays in the app.** No tool returns an email's subject, sender, summary or text, or an email reply draft. The other app's company may train on what it reads, which Google's Limited Use rules forbid for Gmail data. Applications CeeVee made from mail are still listed (company, title, status, dates).

## Keeping it current

`crates/ceevee-mcp/coverage.json` maps every app command to a tool or a written reason it has none.
The test `every_app_command_has_a_tool_or_a_reason` fails when a command is missing. Entries
marked "TODO tool" are the backlog. See CLAUDE.md.

## Where things stand

Every app command has a decision in `coverage.json`: a tool, an exemption with its reason (the approvals queue, mail account access and screen-only actions are never exposed), or a "TODO tool" backlog entry with the tool it should become (document edits, job type changes, and network changes are next).
