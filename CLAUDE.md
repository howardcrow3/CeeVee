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

## Keep the help articles current

Howard's rule: **when a feature is added or changed, its help article changes in the same PR.** Articles are in
`docs/help/*.md` and feed the in-app Help, chat and ceevee.jobs/help. `docs/help/README.md` says how to write one.

1. `docs/help/coverage.json` maps every page, Settings tab and Tauri command to its article. Add new ones there.
2. Articles bold only words that are on screen. `src/lib/help.test.ts` fails when a label they name is renamed or removed.
3. CI job `help-current` fails when a screen, the tray or the extension changed and `docs/help` did not. If help really
   needs no change, put `Help: not needed, <why>` on its own line in a commit message.

## Every screen must be usable, and tested

CI job `ui-usability` (Playwright, `apps/desktop/ui/e2e`) walks every page, the setup wizard and the overlays
in each starting state, and fails on a control that is dead without a reason, covered by an overlay, unnamed, or
a menu that will not close. When you add or change a screen, dialog, wizard step or command, update the specs and
`e2e/fixtures.ts` (see "UI usability tests" in `docs/TESTING.md`). Any disabled button gets a `title` saying why.

Design 2.0 (turtlebox-ui `docs/DATA-ENTRY.md`): no Save buttons (forms keep what you type, using `$lib/autosave.svelte`), new things start from a blank row or a side sheet (`TbSheet`), and modals are only for terms, consent and Settings. Unit tests fail if you add one.

Chat fills forms through the shared right-hand panel: a page with a form renders `<FormChatBinding form="..." values onfill />` (needs a `FormSpec` in `src-tauri/src/form_chat.rs` and a label in `lib/chat-forms.svelte.ts`). Do not add a chat pane inside a page.

## Keep Howard's Claude board current

Howard tracks every Claude session on a kanban board: the claude.ai artifact "Claude board"
(slug `54a6cab9-eec6-4642-b37f-e75474716b01`). Each session has one card at `cards/<session id>`.
An hourly scheduled task also syncs it; this rule makes your own card update right away.

At the end of every turn, if the `mcp__claude-artifacts__db_*` tools are available:

1. Get your session id (`get_session` with no id) once per session, then `db_get` your card
   to learn its version (it may not exist yet).
2. Write it with `db_write`: `merge` with `ifVersion` if it exists, `set` if not. Write only:
   - `kind: "session"`, `sessionId`, `url: "https://claude.ai/code/<session id>"`, `sTitle`
   - `state`: `"waiting"` if you ended the turn asking Howard for something, `"review"` if work is
     ready for him to check (a PR, a draft), `"idle"` if the task is done, `"working"` if work
     continues in the background
   - `activityAt`: now, in Unix milliseconds
   - `sSummary`: one line on what you just did
   - `sNeeds`: one line on what you need from him, or `{"__delete__": true}` when nothing
   - On a new card only: `repo` and `project` (the repository name)
3. When you ask him to choose between named options, also write `options` (short labels) and
   `answer: {"__delete__": true}`. When you give him steps to do, write `checklist`
   (`[{"t": "...", "done": false}]`). These replace the previous question's options and steps.
4. Never write any other field (title, project, labels, userState, assignee, due, snooze,
   archived...): those are his edits on the board. Skip this silently if the tools are missing,
   and don't mention it in your reply unless a write fails.
