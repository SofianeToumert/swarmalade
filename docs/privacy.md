# Privacy and data handling

This page is the contract for what swarmalade reads, keeps, drops and shows:
the hook shim and the OpenCode plugin (capture), `crates/store` (the log),
`crates/adapters` (pull, screen and process sources), `crates/install`, and
the CLI and TUI outputs. It was written for [#7](https://github.com/SofianeToumert/swarmalade/issues/7) (M0, epic [#1](https://github.com/SofianeToumert/swarmalade/issues/1)).

Store, shim, adapter, installer, output and TUI tests will enforce it rule
by rule. Changing a rule means changing this page and its test in the same
change. State and merge rules live in `docs/states.md` ([#6](https://github.com/SofianeToumert/swarmalade/issues/6)), not here. This
page never restates a state rule: it says which fields may reach the fold,
and cites state rule IDs (SRC-6, PROC-9, WA-1, WA-6, REL-2, REL-6, REL-7,
JOIN-4) by reference.

## How to read this page

Every rule is a table row whose first cell is its ID.

- IDs are `PREFIX-n`. The prefixes are distinct from those of
  `docs/states.md`, so test names never collide: `MODE` privacy modes, `FLD`
  permitted structural fields, `NEVER` never-persisted classes, `CAP` capture
  boundary, `SHIM` hook shim, `RO` reading other agents' data, the source
  field tables (`CLH` Claude hooks, `CLR` Claude session registry, `CLM`
  Claude subagent meta, `CLX` Claude teams and jobs, `CXH` Codex hooks, `CXD`
  Codex state db, `CXR` Codex rollouts, `OCP` OpenCode plugin, `OCD` OpenCode
  db, `HRD` herdr screen, `PSC` process scan, `ENV` shim environment),
  `TITLE` prompt titles, `ERR` errors and diagnostics, `STORE` storage and
  retention, `NET` network, `OUT` outputs, `INST` installer boundary, `HYG`
  public-repo hygiene.
- IDs are stable: never renumbered or reused. A removed rule stays in its
  table with the text "Retired" and the reason. New rules take the next free
  number.
- At least one test per rule per enforcing issue: each issue in a rule's
  "Planned enforcement" cell ships its own test for it. A test carries the
  ID in its name, lower-case with underscores:
  `fn cxd_2_title_absent_from_observations`.
- "Planned enforcement" names the issue whose tests are meant to assert the
  rule. No such test exists yet, except for the HYG rules marked
  `xtask/tests/hygiene.rs`. "Proposed: add to #N" means the named issue does
  not cover the rule today and its scope must grow (NET-4).
- `PDn` points to a decision taken where the issues are silent; see
  Decisions below. `PD` keeps them apart from the `Dn` decisions of
  `docs/states.md`.
- Status, per rule:
  - blank: settled;
  - **pending Sx (#N)**: the rule stands, but the named field or value waits
    on that spike, whose resolution updates the rule in the same change;
  - **to confirm in #N**: a provider name or value set no spike covers; the
    named implementation issue confirms or corrects it.
  - A pending marker never makes a MODE-4 text field (a description or a
    summary) kept early: until its spike confirms the field is
    agent-written, it is dropped (MODE-6, PD4), and this takes precedence
    over any "Kept" row that names it. A pending structural field (such as
    CXH-3's parent id) is kept per its row, in FLD form; the spike may
    rename, add or remove it. A message recipient must pass CAP-4's identity
    check before persistence and CAP-7's earlier-record check on read
    (PD32).
- Closed allowlist: a field is kept only if a row on this page says so, in
  the representation FLD gives it. A field no row names, including a field a
  provider adds later, and a value whose representation does not match, is
  dropped (CAP-1, FLD-9). Spikes add rows; they never widen a class.

## Terms

- **free text**: any string written by a person or a model: prompts,
  messages, titles, names, previews, descriptions, summaries, tool inputs and
  outputs, error messages, notification text.
- **agent-written text**: the two kinds of free text MODE-4 allows: a
  delegation call's description and a message summary, both written by the
  delegating or sending agent. They can still echo the user's task, which is
  why `ids` mode drops them.
- **structural field**: a field of one of the FLD kinds (identifier, process
  identity, timestamp, name field, location, closed-set value), in its FLD
  representation.
- **provider title or name**: a provider field that labels a session, thread
  or agent with text that can come from the conversation: Codex `title`,
  `first_user_message` and `preview`; the Claude registry `name`; OpenCode
  session titles; any such field found later.
- **capture**: the step in the hook shim or the OpenCode plugin that turns a
  raw payload into envelope fields, before anything is written (CAP-2).
- **extract**: to copy a value out of parsed input into a swarmalade value
  that outlives the parse. A parser may see bytes it does not extract.
- **persisted artifact**: any file swarmalade writes (table below) and any
  non-interactive output (OUT). Files committed to the repo (fixtures,
  snapshots, scenarios, docs, examples) are not persisted artifacts: NEVER
  and TITLE-4 do not apply to them, HYG-3 does (synthetic data only).
- **installer boundary**: the lossless installer operations of [#27](https://github.com/SofianeToumert/swarmalade/issues/27) and [#28](https://github.com/SofianeToumert/swarmalade/issues/28)
  (backups, atomic-write temp files, the install and dry-run diff). They
  handle the user's own config bytes under INST rules; MODE, FLD, NEVER and
  CAP do not apply to them.
- **display-only**: read live by the interactive TUI, held in memory, never
  in a persisted artifact.
- **active mode**: the `privacy` value in effect when a record is written or
  an output is generated, as last read at a MODE-10 read point (MODE-1).
- **terminal control characters**: C0 controls (U+0000 to U+001F), DEL
  (U+007F), C1 controls (U+0080 to U+009F) and the bidi embedding,
  override and isolate controls (U+202A to U+202E, U+2066 to U+2069)
  (FLD-10, PD25).

Persisted artifacts. Locations are PD17: [#23](https://github.com/SofianeToumert/swarmalade/issues/23) names only "the user state
dir". Paths without a leading `~` are relative to
`~/.local/state/swarmalade/`.

| Artifact | Where | Written by | May hold |
|---|---|---|---|
| Event log segments | `~/.local/state/swarmalade/events/YYYY-MM-DD.jsonl` | shim, OpenCode plugin, TUI (observations, observer-lock holder only) | envelopes and observations allowed by MODE, FLD and the source tables |
| Prune stamp | `events/.last-prune` | shim, TUI, `status` | nothing (its mtime is the stamp, PD18) |
| Error log | `shim-errors.log` | shim, OpenCode plugin | ERR-1 records only |
| UI state | `ui.json` | TUI | enumerated preferences only (PD8) |
| Install manifest | `install-manifest.json` | installer | INST-1 fields only |
| Locks and debounce stamps | `observer.lock`, the herdr report stamp ([#74](https://github.com/SofianeToumert/swarmalade/issues/74)) | TUI, shim, detached herdr report | no user data |
| Config | `~/.config/swarmalade/config.toml` | the user only | swarmalade never writes it (STORE-1, PD17) |
| Backups (installer boundary) | `backups/<file>.<ts>` | installer | byte copies of agent config files (INST-2, PD16) |
| Temp files (installer boundary) | `.swarmalade-tmp-*` next to the target config | installer | the edited config, until rename or cleanup (INST-3) |

Outputs (OUT): `status --json`, `status --line`, `doctor`, `hooks status`,
herdr tokens, `demo --bench` results and `replay --render`. The install and
dry-run diff is in the installer boundary (INST-4). Repo files (fixtures,
snapshots, scenarios, docs and examples) are not persisted artifacts; HYG
governs them.

## Privacy modes

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| MODE-1 | The `privacy` key in the config takes `summary` or `ids`. When the config file is absent, or has no `privacy` key, the mode is `summary` (the default). A config file that is present but cannot be read or parsed, and a `privacy` value other than these two, act as `ids` (fail closed, PD2). | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| MODE-2 | In `ids` mode a record holds only structural fields (FLD), as listed in the source tables; closed-set values count as structural (PD1). ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 2) | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| MODE-3 | While `ids` is active (as read at the writer's last MODE-10 read point), no newly written record and no newly generated output (OUT) holds a description or a summary: neither MODE-4 field. Records written earlier are MODE-7's case. A test switches the config to `ids` between two writes of a long-lived writer and asserts the second record holds neither field. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#56](https://github.com/SofianeToumert/swarmalade/issues/56), [#59](https://github.com/SofianeToumert/swarmalade/issues/59), [#81](https://github.com/SofianeToumert/swarmalade/issues/81) |
| MODE-4 | `summary` mode keeps what `ids` keeps plus exactly two kinds of agent-written text: a delegation call's description, truncated to 120 characters, and a message summary, truncated to 160 characters. No other free text is kept in any mode. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 1) | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#81](https://github.com/SofianeToumert/swarmalade/issues/81) |
| MODE-5 | Truncation counts Unicode scalar values and cuts at a character boundary; nothing is appended. A 121-character description keeps its first 120 characters. PD3. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| MODE-6 | A field counts as a MODE-4 field only once its source row names it: the Claude delegation `description` and subagent meta `description` (CLH-4, CLM-2), the Claude SendMessage summary (CLH-4), the OpenCode `task` description (OCP-3). Codex has none unless [#52](https://github.com/SofianeToumert/swarmalade/issues/52) finds one. Until a spike confirms a field is agent-written, it is dropped (PD4); this takes precedence over every pending "Kept" row. S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9), Claude Code 2.1.346): the Agent `description` and the meta `description` are written by the delegating model; a description the user dictates flows through unchanged, and still counts as agent-written (user decision). The SendMessage `summary` is agent-written only when it differs from the first line of a plain-text `message`: when the model leaves it out, the provider fills it with that first line, which is message content (NEVER-1, NEVER-5), so the shim compares them in memory and drops a summary that matches (CLH-4). The comparison: the first line is the part of the message before the first `\n`, with one trailing `\r` removed; the summary, that first line and the whole message are each trimmed of leading and trailing whitespace and have every internal run of whitespace collapsed to one space. Whitespace here is exactly the characters with the Unicode `White_Space` property (the set Rust's `char::is_whitespace` tests) plus U+FEFF; every capture point that runs this comparison uses that set (MODE-9), not JavaScript's `\s`, which lacks U+0085. A wider set only causes more drops. The payload is decoded strictly: invalid UTF-8, or a `\u` escape of a lone surrogate, fails the parse, so nothing from that payload is compared or kept. Then the normalized summary is stripped repeatedly of one trailing `…` (U+2026) or `...`, or one trailing U+FFFD, each with the whitespace just before it, until neither applies; the order does not matter, so a summary the provider cut mid-surrogate and then ended with an ellipsis (the prefix, U+FFFD, then `…`) is stripped to its prefix. The comparison runs in memory on the raw values, before FLD-10's sanitizing and MODE-5's truncation. The summary is dropped when its result equals the normalized first line, is a prefix of it, or is a substring of the normalized message (an empty result is a prefix of every line, so it is dropped); it is kept only otherwise. S2's evidence (scenario B5) covered one case: a short first line, with no leading blank line and no CRLF. How the provider fills the summary from a long first line (whether it cuts it, and whether it appends an ellipsis) was not observed; the ellipsis strip, with the prefix and substring tests, is the conservative guard for it. A leading blank line and CRLF line ends were not observed either; the substring test and the `\r` removal cover them conservatively. A summary on a structured message (a `message` that is not a plain string) is dropped. | Summary of a structured message: pending S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)), authorship not established; OpenCode: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)); Codex: to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| MODE-7 | The mode applies when a record is written, as read at the writer's last MODE-10 read point. Switching from `summary` to `ids` does not rewrite older segments; MODE-8 hides their text at once and STORE-3 removes it. PD5 (user decision). | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23) |
| MODE-8 | In `ids` mode nothing displays a description or a summary, even one an older record still holds: the TUI (tree, graph, ticker, timeline, detail pane), `replay --render` of an older log, and every OUT output. PD5. | | [#82](https://github.com/SofianeToumert/swarmalade/issues/82), [#66](https://github.com/SofianeToumert/swarmalade/issues/66), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| MODE-9 | The shim and the OpenCode plugin read the same `privacy` key from swarmalade's config, at the read points of MODE-10, and apply the same allowlist and the same MODE-6 summary comparison (its whitespace set, strict decoding and trailing-ellipsis and U+FFFD strip included). | | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| MODE-10 | Read points: the shim reads `privacy` once per invocation. A long-lived writer (the OpenCode plugin, the TUI observation writer) checks the config file's modification time and size before each record write and re-reads `privacy` when either changed, so the first record written after a config change uses the new value. Each non-interactive command (`status`, `status --json`, `replay --render`, `doctor`, `hooks ...`) reads `privacy` once at its start and uses that value for its whole run. At every read point, an absent config file gives `summary`, and a config file that is present but cannot be read or parsed gives `ids` (MODE-1, PD2). PD22. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#56](https://github.com/SofianeToumert/swarmalade/issues/56), [#23](https://github.com/SofianeToumert/swarmalade/issues/23) |

## Permitted structural fields

The only kinds MODE-2 allows, each with its stored representation. A value
that does not fit its representation is dropped, never stored raw (FLD-9).
Length and charset limits are PD19. These shape checks bound how a value is
stored; they do not prove a value is structural. Only a source row makes a
field structural, and a free-text field that happens to fit a shape (a
short name, a slug) is still dropped unless a row keeps it.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| FLD-1 | Identifier (session, agent, thread, turn, call, task, request, permission, pane or workspace id): an opaque string of at most 128 bytes with no whitespace and no terminal control characters (Terms) (PD19). | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| FLD-2 | Process identity: pid and process start time, as integers or as the provider's start-time token under FLD-1's limits. | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| FLD-3 | Timestamp: normalized to the envelope's timestamp type; the provider's string form is not kept. | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18) |
| FLD-4 | Event name: from the mapper's known event list for that agent. An unknown name is dropped with its record or mapped to `unknown`, never stored raw (PD20). | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| FLD-5 | Tool name: at most 128 bytes of letters, digits and `_ - . :`; otherwise dropped (PD19). | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| FLD-6 | Agent kind: the `AgentKind` enum ([#18](https://github.com/SofianeToumert/swarmalade/issues/18)). Agent type, role and nickname: at most 64 characters, one line, no terminal control characters (Terms); otherwise dropped (PD19). | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| FLD-7 | Location: cwd as an absolute path; project derived from cwd; branch as a git ref name. Paths from any other field are never kept. A cwd, project or branch that contains a terminal control character (Terms) is dropped (FLD-9, FLD-11). | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| FLD-8 | Closed-set value: an enum member, boolean or bounded number from a set a source row names (registry status, notification type, permission outcome, failure code, background and delegating flags, the Claude `launched` flag and `send_outcome` code (CLH-13), spawn depth, archived flag, edge status, Codex source kind, herdr agent status, byte counts). PD1. | Sets: pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)), S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11)), S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)); failure codes: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#61](https://github.com/SofianeToumert/swarmalade/issues/61) |
| FLD-9 | A value outside its kind's representation, or an enum value outside its set, is dropped (the field is omitted). PD20. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| FLD-10 | MODE-4 text is sanitized at every point where it is extracted, before truncation (MODE-5): at capture (the shim and the OpenCode plugin) and in pull adapters (the Claude subagent meta `description`, CLM-2, [#26](https://github.com/SofianeToumert/swarmalade/issues/26)). Every terminal control character (Terms) is removed. A description or summary made only of such characters is dropped. Log readers apply the same sanitizing again on read (CAP-7). PD25. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#56](https://github.com/SofianeToumert/swarmalade/issues/56), [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| FLD-11 | A cwd, project or branch that contains a terminal control character (Terms) is dropped, not sanitized: a cleaned path would name another location. This holds at every point where one is extracted: capture, the registry and database polls, and the process scan. PD25. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57), [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |

## Never persisted

Each row holds for every persisted artifact (Terms) in either mode, except
the installer boundary (INST-2 to INST-4), which carries the user's own
config bytes under its own rules. Committed repo files are HYG-3's case,
not this section's. A leak test will seed the class with a unique marker
and assert that the marker appears in no persisted artifact (log,
observations, error log, `ui.json`, manifest, OUT outputs).

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| NEVER-1 | Prompts and user messages: Claude `UserPromptSubmit` `prompt`, Codex user messages, OpenCode `chat.message` content. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| NEVER-2 | Provider titles and names (Terms). Regression fixture: a Codex thread whose `title` equals its `first_user_message` appears in no persisted artifact. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 3) | | [#58](https://github.com/SofianeToumert/swarmalade/issues/58), [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| NEVER-3 | Tool inputs outside the capture allowlist (CAP-4): commands, file paths, patterns, URLs, code. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| NEVER-4 | Tool outputs and tool error text (Claude `tool_response`, failure error text, OpenCode tool output). Exactly these closed-set codes, which the mapper derives in memory, are not tool output: CAP-5's failure code (`ToolFailed.reason`) and CLH-13's `launched` and `send_outcome`. Each holds none of the output's bytes. CAP-5's permission outcome codes fall under the same exception, on the same terms, once S3 settles their set. No other value derived from tool output or error text falls under this exception. PD34. | Permission outcome codes: pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| NEVER-5 | Assistant messages and reasoning, transcripts, rollout message content, file contents. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#54](https://github.com/SofianeToumert/swarmalade/issues/54) |
| NEVER-6 | Account and identity fields: `creator_*`, account and organisation ids, emails, the user-name fields of account and identity records, auth tokens, API keys. A user name inside a kept path (a cwd under `/home/<user>/`) is FLD-7's case, not this row's. | | [#54](https://github.com/SofianeToumert/swarmalade/issues/54), [#58](https://github.com/SofianeToumert/swarmalade/issues/58) |
| NEVER-7 | Notification, permission and question text (Claude Notification `message`, permission prompt text, OpenCode question text). Only the event and its closed-set type are kept. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| NEVER-8 | Command lines and raw executable names of other processes (PSC-2), their environments, and the shim's own environment except ENV-1. | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62), [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| NEVER-9 | Raw payload bytes, in whole or in part, outside the capture allowlist (CAP-2). | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |

## Capture boundary and hook shim

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CAP-1 | Capture is an allowlist per agent and mode: the envelope holds only the fields this page's source tables mark kept, in FLD form, and the closed-set codes they derive (CAP-5, CLH-13). A payload with every known field plus an unknown field carrying a marker produces an envelope without the marker. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| CAP-2 | Capture runs in memory before any write. Raw payload bytes never reach disk: not in the log, temp files, the error log or a crash dump. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| CAP-3 | The envelope (v1, [#18](https://github.com/SofianeToumert/swarmalade/issues/18)) carries the capture `ts`, the agent kind, the event name and the correlation ids (session id, `agent_id`, `tool_use_id`, turn id, `task_id`, `request_id`) when present, all as FLD values. | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CAP-4 | From a tool call the envelope keeps the tool name and only these input fields: the background flag; the subagent or agent type; the task id for task tools (Claude: only in CLH-4's task-id form); the wait target id for explicit-wait tools (CLH-11, CXH-4); the verified message recipient (below); and the MODE-4 fields in `summary` mode. A recipient that is a name, a `name@team` id, `main`, `*`, a session id or a session title is dropped; a session title is also NEVER-2's case. Before writing the envelope, the shim must verify that the recipient is an FLD-1 id in CLH-1 subagent form and matches, byte for byte, a valid unflagged `agent_id` on an earlier record in the same session (CAP-7). If evidence is unavailable within the shim budget or the destination could still be a teammate or team name (CLH-9), omit the recipient and keep the rest of the allowed record. A teammate named `a0123456789abcdef` passes the shape check but its name must never reach the log. Field names per tool are CLH-4's. PD32. | Background Bash and wait targets: pending S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)); OpenCode: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#52](https://github.com/SofianeToumert/swarmalade/issues/52), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| CAP-5 | `ToolFailed.reason` and permission outcomes are closed-set codes chosen by the mapper, never provider error or prompt text. | Permission outcomes: pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)); failure code set: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CAP-6 | The OpenCode plugin is a capture point: CAP-1 to CAP-5, FLD-10, MODE-9, MODE-10 and STORE-2 apply to it as to the shim. It also follows SHIM-1's equivalent: it writes nothing to the console, and the plugin's entry function and every callback are wrapped so that no exception or rejected promise escapes into OpenCode. Its errors become ERR-1 code-only records or nothing. | | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| CAP-7 | Every log reader (the tailer, the TUI, `replay`, `status`) re-applies CAP-1, the FLD checks and FLD-10's sanitizing to each record it reads: a field the source tables do not keep, or a value outside its FLD form, is dropped before use or display, and MODE-4 text is sanitized again. A reader applies CLH-1's test to a Claude record that carries an `agent_id` (an `agent_id` key with any value, `null`, empty and non-string values included, CLH-1): it keeps `agent_id` and `agent_type` only on `SubagentStart`, `SubagentStop`, `PreToolUse` and `PostToolUse`, and only when the id passes FLD-1 and has the CLH-1 subagent id shape. A reader also enforces the required ID on `SubagentStart` and `SubagentStop`. If it is missing, the reader drops `agent_type` and treats the record as `agent_id_invalid` even if the log omitted the flag, so it never reads that `agent_type` as a root type. A reader reads every unflagged Claude record with no `agent_id` key as naming the root session (CLH-1, states.md REL-7, JOIN-1); the event decides only whether `agent_type` is kept. A reader keeps a root `agent_type` only on a genuine root event (CLH-1): no `agent_id` key and no flag in the record, and one of `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` and `SessionEnd`; on a flagged record, and on every other event with no `agent_id` key, it drops `agent_type`. CLH-1's teammate-indicator test runs at capture only, since neither the indicator keys nor the environment variable are kept. A reader that drops a Claude `agent_id` (outside FLD-1 or that shape, or on any other event) treats the record as flagged `agent_id_invalid` (CLH-1, states.md JOIN-4), so it never reads the record as the root session's. A reader applies the same test to a Claude subagent meta observation (CLM-1): an observation whose agent id fails FLD-1 or the CLH-1 subagent id shape is skipped whole, and a parent claim (`parentAgentId`) that fails it is dropped, so the observation carries no parent claim (states.md REL-7). A recipient (CAP-4) is kept and displayed only if it is in FLD-1 and CLH-1 subagent form and equals, byte for byte, a validated `agent_id` of an earlier unflagged record in the same session in log order; otherwise the reader drops it. The result depends only on the log, so every reader of the same log keeps the same recipients. PD32. A reader likewise drops a Claude task id (`task_id`, `taskId`) outside CLH-4's task-id form (1 to 10 ASCII digits) and otherwise keeps the record, setting no flag (CLH-4, CLH-8), as it does for a dropped recipient. A log handed to `replay` is untrusted input. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| SHIM-1 | The shim writes nothing to stdout or stderr (hook output can enter the agent's context or transcript) and always exits 0. As the agent sees it, this holds on every path, a runtime abort included: the installed hook command (INST-8) silences the shim's output and turns every exit status, death by a signal included, into 0. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| SHIM-2 | The shim consumes stdin until end of file, within a budget of 64 MiB and 2 s from start (PD24); whichever is reached first, it stops reading and closes stdin, so a stdin that never closes cannot block it. It buffers and parses at most the first 8 MiB; bytes past that cap are consumed and discarded without being buffered or parsed. A payload over 8 MiB is not captured: it yields only an ERR-1 record with code `input_too_large`. A budget stop is not captured either: it yields only an ERR-1 record with code `input_too_large` (64 MiB) or `input_timeout` (2 s). | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| SHIM-3 | The shim opens no network connection and takes no blocking lock. Its only side effects are the log append, the prune and its stamp (STORE-4), the error log (ERR), the herdr debounce stamp and the spawn of the detached herdr report (SHIM-4, OUT-1). | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| SHIM-4 | The detached herdr report child, and every `herdr` process it runs, gets stdin, stdout and stderr on the null device and runs fully detached (own session, not waited on), so it can neither write into the agent's hook output nor hold the hook open. The shim starts the child from its own executable path. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| SHIM-5 | The shim and the detached report never resolve `herdr` through the hook's inherited `PATH`, which a project can change. They run the absolute path that `hooks install` resolved once and recorded in the manifest (INST-1), and skip the report if that path is missing or not an executable regular file. PD23. | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| SHIM-6 | The shim runs its body under `catch_unwind`, with a panic hook that prints nothing, and keeps `panic = unwind` in its build. A panic writes only an ERR-1 record with code `panic`, and the shim exits 0. Aborts (stack overflow, out of memory, a panic while panicking) bypass `catch_unwind`: the runtime writes to stderr and the process dies by a signal, so the shim itself cannot exit 0. It cannot redirect its own descriptors either (the workspace sets `unsafe_code = "forbid"`). The installed hook command (INST-8) therefore sends the shim's output to the null device and gives the agent status 0, so SHIM-1 holds as the agent sees it. The shim never disables `serde_json`'s recursion limit, so deep nesting is a parse error, not a stack overflow. PD26. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |

## Reading other agents' data

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| RO-1 | Other agents' SQLite databases (Codex state db, OpenCode db) are opened read-only with `mode=ro`. `immutable=1` is used only on copied snapshots in tests. | | [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57), [#15](https://github.com/SofianeToumert/swarmalade/issues/15) |
| RO-2 | Adapters never create, write, lock, rename or delete files in another agent's directories, apart from what SQLite itself does to open a WAL database read-only. | SQLite sidecars: pending S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) | [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| RO-3 | Database polls select named columns only, never all columns. Title, name and preview columns are never selected by a poll. Only the TITLE-3 display read selects a title, and only Codex `title` and OpenCode `title`; `first_user_message` and `preview` are never selected, even for display (CXD-2). | | [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| RO-4 | Claude transcript files (`transcript_path`) are never opened. PD12. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| RO-5 | Codex rollouts are read line by line. Only the fields of the CXR allowlist (CXR-1, CXR-2) are extracted; the rest of each line is discarded in memory and never logged. | | [#54](https://github.com/SofianeToumert/swarmalade/issues/54) |
| RO-6 | Each source reads only the locations its table's Locations line names; swarmalade does not scan agent directories beyond them. A location that is still pending carries its marker in the Status cell of its table's rows (CLM-1, CLX-1, CXR-1, OCD-1, HRD-1) and changes with them. | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57), [#61](https://github.com/SofianeToumert/swarmalade/issues/61), [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |

## Source field tables

One table per source, each preceded by a **Locations:** line. "Kept" means
kept in observations or envelopes, in both modes and in FLD form, unless the
row says `summary` only. Every table ends with an "everything else dropped"
row, so CAP-1 has a row to cite.

**Claude hooks (`CLH`)**, via the shim.

**Locations:** the hook payload on stdin and the shim's environment (ENV); no
files.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CLH-1 | Kept: `session_id`, `hook_event_name`, `cwd`, `tool_name`, `tool_use_id`. A payload **carries an `agent_id`** when it has an `agent_id` key, whatever its value: `null`, an empty string and a non-string value count, and each fails the test below. On a record whose payload carries an `agent_id`, `agent_id` and `agent_type` are kept only on `SubagentStart`, `SubagentStop`, `PreToolUse` and `PostToolUse`, and there only when the `agent_id` passes FLD-1 and has the Claude subagent id shape: `a` followed by exactly 16 lowercase hex characters (`0`-`9`, `a`-`f`). On Claude Code 2.1.346, spikes S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)) and S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) saw that shape for every subagent kind observed: general-purpose, Explore, custom, fork, nested, internal agents (which fire `SubagentStop` with no `SubagentStart`), and the subagents a teammate spawns. Both `SubagentStart` and `SubagentStop` require a valid `agent_id`. If it is missing, the shim drops `agent_type` and sets `agent_id_invalid` (FLD-8), and the record is never read as a root type. On every other event (`PostToolUseFailure`, `PermissionRequest`, `TaskCreated`, `TaskCompleted`, `TeammateIdle` and every other event included), and for every id outside that shape, both fields are dropped and flagged: when the payload carries an `agent_id`, the shim drops `agent_id` and `agent_type` and sets the closed-set flag `agent_id_invalid` (FLD-8), so no reader takes its absence for the root (states.md JOIN-4, REL-7). A flagged record keeps no `agent_type` and is never a genuine root event. Teammates (S2): an in-process teammate's events carry the lead's `session_id` and an `agent_id` of the form `a<teammate name>-<16 hex>`, which embeds the teammate name and never has the subagent id shape, so every teammate record is flagged; its `agent_type` equals the teammate name (CLH-9). A teammate id in `name@team` form fails the shape too. **Root records.** Every unflagged record whose payload carries no `agent_id` names the root session (states.md REL-7, JOIN-1), on every event. Which event it is decides only whether its `agent_type` is kept. A **genuine root event** is such a record (no `agent_id` key, no flag) that carries no teammate indicator (below) and is one of the six events S2 saw carry a root `agent_type`: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop` and `SessionEnd`. It keeps `agent_type` (FLD-6) as the root session's agent type: S2 saw it on every one of these events in a session run with `--agent`, and on no root event of a session run without it. On every other record with no `agent_id` key, `agent_type` is dropped; the record still names the root. **Teammate indicator.** The shim keeps a root `agent_type` only when the session shows no sign of teams. A record carries a teammate indicator when (a) the hook process environment has `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` set to a non-empty value other than `0`, or (b) the payload has a top-level `teammate_name` or `team_name` key, whatever its value. With either, the record is treated as a possible teammate's: the shim drops its `agent_type` even when it has no `agent_id`, since a teammate's `agent_type` is its name (CLH-9). The variable is read in memory at capture and never kept. This is the conservative choice, by the same drop-until-confirmed default as PD4: only in-process teammates were observed, and a teammate in another mode (tmux or split panes, a separate process) might send events with no `agent_id`, no indicator key and its name as `agent_type`; such a record would name the root and, under (b) alone, pass the root test. The cost: in a team session the lead's `--agent` type is dropped too, so the root shows no agent type there; sessions without teams keep it. Evidence (S2, scenarios C2 and D1): both keys appeared only on `TeammateIdle`, which also carries the teammate's `agent_id`; the lead's root events in the team session (run with the variable set to `1` and without `--agent`) carried neither key and no `agent_type`, and the plain `--agent` session ran without the variable and carried neither key, so its root `agent_type` is kept. Neither the keys (CLH-12) nor the variable are kept, so only the shim can apply this test; a log reader trusts the root `agent_type` a record kept (CAP-7). Until [#25](https://github.com/SofianeToumert/swarmalade/issues/25) and [#26](https://github.com/SofianeToumert/swarmalade/issues/26) confirm separate-process teammate payloads, (a) stays (Status). The `--agent` name is kept, unlike a teammate name (CLH-9): it is a CLI or config identifier that names an agent definition, like a custom `subagent_type`, and FLD-6 caps it; it is not free text from the conversation. | The subagent id shape (to revisit: a Claude version change could alter the id form); teammate modes other than in-process (tmux, split panes, separate processes): whether their events carry an `agent_id` or a `teammate_name` or `team_name` key, to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) and [#26](https://github.com/SofianeToumert/swarmalade/issues/26). If every such teammate event is confirmed to carry one, the environment test (a) can be removed, which keeps the lead's `--agent` type in team sessions again | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-2 | Kept: the turn id when the payload carries one. The candidate is `prompt_id`: spike S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)), Claude Code 2.1.346, saw it on every observed event except `SessionStart`, but recorded only its presence, not whether it changes per prompt. Until [#25](https://github.com/SofianeToumert/swarmalade/issues/25) confirms it as the turn id, `prompt_id` is dropped (CLH-12). | Claude turn ids (`prompt_id`): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-3 | `UserPromptSubmit`: the event is kept (it starts a turn); `prompt` is dropped (NEVER-1). | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-4 | `tool_input`: only CAP-4 fields. The `Agent` tool (and `Task`, its earlier name): `run_in_background` (kept only when the payload carries it: an absent field is never stored as `false`; states.md REL-7 and D39 read it), `subagent_type`, and `description` (`summary` only, at most 120 characters). SendMessage: `to`, kept only after CAP-4 verifies the subagent identity before persistence, and `summary` (`summary` only, at most 160 characters), kept only when `message` is a plain string and `summary` does not match it under MODE-6's comparison (strict decoding; normalization of the summary, the first line and the message over Unicode `White_Space` plus U+FEFF; trailing `…`, `...` and U+FFFD stripped from the summary, each with the whitespace before it, repeatedly until neither applies, an empty result dropped; compared in memory before FLD-10 and MODE-5). The task tools `TaskCreate`, `TaskUpdate`, `TaskList` and `TaskGet` are not delegation tools. A Claude task id (the `TaskUpdate`, `TaskGet` and `TaskList` `taskId`; the `TaskCreated` and `TaskCompleted` `task_id`, CLH-8) is kept only in the form S2 observed: a string of 1 to 10 ASCII digits (`0`-`9`). S2 saw only decimal ids. Any other value is dropped (FLD-9), and the record is otherwise kept as it is: no flag is set for it. `TaskCreate` keeps no input field: S2 saw only `subject` and `description` in its `tool_input`, and the new task's id only in its `tool_response`, which stays dropped (CLH-5, CLH-13); the id comes from the `TaskCreated` hook's `task_id` (CLH-8). `TaskUpdate` keeps only `taskId`, the task id (CAP-4); S2 saw `taskId` and `status`, and `status` is dropped. `TaskGet` and `TaskList` were not observed: they keep only a `taskId` input if one is present. Every other task tool input, `subject` and `description` included, is dropped. Everything else in `tool_input` is dropped, by name included: Agent `prompt`, `name`, `team_name`, `model`, `isolation` and `mode`; SendMessage `message`, `content`, `recipient`, `type`, `approve`, `request_id` and the undocumented keys S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) saw on `PreToolUse`. PD32. | Background Bash and task tools: pending S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-5 | `PostToolUse` and `PostToolUseFailure`: `tool_response` and error text dropped, except the CLH-13 codes derived from it; a failure is kept as a CAP-5 code. | Pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)); failure codes: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-6 | `Notification`: the notification type is kept (FLD-8); `message` and any title are dropped. | Types: pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-7 | `PermissionRequest`: the tool name is kept; tool input and permission suggestions are dropped. | Pending S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-8 | `TaskCreated` and `TaskCompleted`: the task id (`task_id`) is kept only in CLH-4's task-id form (1 to 10 ASCII digits), otherwise dropped; task subject and description are dropped. | Pending S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-9 | `TeammateIdle` and team events: teammate and team names are dropped (user decision). S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9), Claude Code 2.1.346): a teammate name is chosen by the model or dictated by the user, so it is free text; the team name is derived from the lead session (`session-` and the session id's first 8 characters). The name also reaches other fields: a teammate's `agent_type` equals its name and its `agent_id` embeds it, both dropped under CLH-1; the Agent `name` input and the `teammate_id` (`name@team`) in its `tool_response` are dropped (CLH-4, CLH-5). | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-10 | Retired. S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)), Claude Code 2.1.346: none of the observed hook events (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `SubagentStart`, `SubagentStop`, `Stop`, `SessionEnd`) carried a parent agent id or parent tool-use id; parentage comes from CLH-1 `tool_use_id` and `agent_id` and from CLM-1 `toolUseId` and `parentAgentId` (states.md REL-7). | | |
| CLH-11 | Kept: the wait target id of an explicit-wait tool call (the waited agent, task or job id), as an FLD-1 identifier, for states.md WA-1 and WA-6. | Pending S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-12 | Everything else dropped, including `transcript_path`, the permission mode (`permission_mode`) and assistant messages, the fields S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) observed (`source` and `model` on `SessionStart`; `reason` on `SessionEnd`; `teammate_name` and `team_name` on `TeammateIdle`; `task_subject` and `task_description` on `TaskCreated` and `TaskCompleted`; one undocumented top-level string key in interactive sessions only, the same key on every observed event (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `TeammateIdle`, `Stop` and `SessionEnd`), next to S1's object where that appears; the fixtures name it `demo_unknown_2` and S1's object `demo_unknown`; print-mode (`-p`) sessions carried none beyond S1's object), and the fields spike S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)) observed: `agent_transcript_path` on `SubagentStop`; `last_assistant_message`, `stop_hook_active`, `background_tasks` and `session_crons` on `Stop` and `SubagentStop`; `effort` (with every key inside it) and `model` on `PreToolUse`, `PostToolUse`, `Stop` and `SubagentStop`; `duration_ms` on `PostToolUse` only. Also dropped: `prompt_id` until [#25](https://github.com/SofianeToumert/swarmalade/issues/25) confirms it (CLH-2), and any key outside this table, such as the undocumented top-level object S1 saw on every `PreToolUse`, `PostToolUse`, `Stop` and `SubagentStop` (CAP-1). | `prompt_id`: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |
| CLH-13 | `PostToolUse` of a delegation or SendMessage call: the shim derives closed-set codes (FLD-8) in memory from one allowlisted `tool_response` value and keeps only them. The `Agent` tool (and `Task`, its earlier name): `launched`, from `status`: `async_launched` and `teammate_spawned` give `true`, `completed` gives `false`, any other value or none gives no code. SendMessage: `send_outcome`, from the boolean `success`: `true` gives `delivered`, `false` gives `error`, anything else gives no code. On Claude Code 2.1.346 (S2, [#9](https://github.com/SofianeToumert/swarmalade/issues/9)) a send to a recipient that does not exist ended with `PostToolUse` and `success: false`, not `PostToolUseFailure`. Every other part of `tool_response` stays dropped (CLH-5, NEVER-4); the task tools (`TaskCreate`, `TaskUpdate`, `TaskList`, `TaskGet`) get no code. PD34. | | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |

**Claude session registry (`CLR`)**.

**Locations:** `~/.claude/sessions/<pid>.json`.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CLR-1 | Kept: `sessionId`, `pid`, `procStart`, `cwd`, `status` (FLD-8 set, mapped per states.md SRC-6), `updatedAt`, `statusUpdatedAt`. | Fields and `shell`: pending S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11)) | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| CLR-2 | `name` is a provider name: never extracted by the poll, display-only under TITLE-3, never persisted. | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| CLR-3 | Everything else dropped, `kind`, `entrypoint` and `version` included. | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |

**Claude subagent meta (`CLM`)**.

**Locations:** the session's `subagents/agent-<id>.meta.json` files under
`~/.claude/`.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CLM-1 | Kept: the agent id (the file name between `agent-` and `.meta.json`, equal to the hook `agent_id`), `agentType`, `toolUseId`, `parentAgentId` (the delegating agent's id; observed on Claude Code 2.1.346, for the root session and its subagents, only at `spawnDepth` 2 and deeper, absent for children of the root; a teammate's subagent has `spawnDepth` 1 and a `parentAgentId`, see below; PD33), `spawnDepth`, `finished`, `revivedAt`. Both ids get CLH-1's subagent id test: FLD-1 plus the subagent id shape, `a` followed by exactly 16 lowercase hex characters, as observed on Claude Code 2.1.346. A meta file whose file-name agent id fails it is skipped whole, since there is no valid node to attach it to. A `parentAgentId` that fails it is dropped (FLD-9), so states.md REL-7 has no parent claim. S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)): an in-process teammate's own meta file (no `toolUseId`, `spawnDepth` 0) has a teammate id and is skipped; the meta of a subagent a teammate spawns has a subagent id, `spawnDepth` 1 and a `parentAgentId` equal to the teammate id, which is dropped. | Meta file location: to confirm in [#26](https://github.com/SofianeToumert/swarmalade/issues/26); `revivedAt`: pending S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11)); the subagent id shape check (to revisit: a Claude version change could alter the id form) | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| CLM-2 | `description`: the delegation description, `summary` only, at most 120 characters; dropped in `ids`. It matches the call's `description` (S1) and is agent-written (S2, MODE-6). | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| CLM-3 | Everything else dropped, `model` and `requestShape` included. | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |

**Claude teams and jobs (`CLX`)**.

**Locations:** none are read. S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9), Claude Code 2.1.346, in-process
teammates) found team state under the Claude config directory:
`teams/session-<8>/config.json`, `teams/session-<8>/inboxes/<agent>.json` and
`tasks/session-<8>/`. S6 names job locations.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CLX-1 | Nothing is read or kept (user decision). Team files, as S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) observed them: `teams/session-<8>/config.json` holds the team name, the lead's agent and session ids, and one member entry per agent (agent id `name@team`, name, agent type, backend type, cwd, join time, pane id, subscriptions; for teammates also model, color and plan-mode flag). Each `inboxes/<agent>.json` is a JSON array of messages (sender name, text, optional summary, timestamp, read flag, optional color, type); entries are removed once delivered. `tasks/session-<8>/` holds one `<N>.json` per task (id, subject, description, status, blockers) plus `.lock` and `.highwatermark`; a task file goes when its task completes. The team directory is removed when the session exits; the tasks directory stays. Message bodies, names and task text are free text and are never kept (NEVER-1, NEVER-2, NEVER-5). | Jobs: pending S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |

**Codex hooks (`CXH`)**, via the shim.

**Locations:** the hook payload on stdin and the shim's environment (ENV); no
files.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CXH-1 | Kept: `session_id` (root scope), `agent_id`, `hook_event_name`, `tool_name`, `cwd`, and the turn id and tool-use id when present. | | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |
| CXH-2 | The prompt, `tool_input` (except CXH-4) and tool output are dropped. No Codex field is a MODE-4 field. | Agent-written Codex fields: to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |
| CXH-3 | Kept: the native parent id of a nested child, from S7's signal, as an FLD-1 identifier, for states.md REL-2 and REL-6. | Pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |
| CXH-4 | Kept: the wait target id of a `wait` call, as an FLD-1 identifier, for states.md WA-1 and WA-6. | Codex `wait`: to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |
| CXH-5 | Everything else dropped. | | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |

**Codex state db (`CXD`)**.

**Locations:** the state database `~/.codex/state_<n>.sqlite` and its `-wal`
and `-shm` sidecars.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CXD-1 | Kept: thread id, `updated_at_ms`, cwd, branch, `agent_role`, `agent_nickname`, `archived`. From `source`, only the extracted source kind (FLD-8 enum) and a parent thread id if present (FLD-1); the whole value is never kept. | `source` shape, `agent_path`: pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| CXD-2 | `title`, `first_user_message` and `preview` are never selected by the poll (RO-3); `title` is display-only under TITLE-3; none is persisted. Codex titles are often the first user message verbatim. | | [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#58](https://github.com/SofianeToumert/swarmalade/issues/58) |
| CXD-3 | Kept: the spawn edge parent id, child id and status (`open` / `closed`). | Pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| CXD-4 | Everything else dropped: every other column is never selected, account columns included. | | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |

**Codex rollouts (`CXR`)**.

**Locations:** rollout files under `~/.codex/sessions/`.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| CXR-1 | Kept: the event type (`task_started`, `turn_started`, `task_complete`, `turn_complete`, `turn_aborted`, the result-returned event), turn id, thread ids, timestamps. | Result-returned event, file layout: pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#54](https://github.com/SofianeToumert/swarmalade/issues/54) |
| CXR-2 | `session_meta`: from `source`, only the source kind (FLD-8) and a parent thread id (FLD-1); `creator_*` and every other field dropped. | Parent signal: pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#54](https://github.com/SofianeToumert/swarmalade/issues/54) |
| CXR-3 | Everything else dropped: message content, reasoning, tool calls and tool outputs (RO-5). | | [#54](https://github.com/SofianeToumert/swarmalade/issues/54) |

**OpenCode plugin (`OCP`)**.

**Locations:** the plugin's callback arguments in the OpenCode process; no
files read.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| OCP-1 | Kept: session id, parent session id, event type, tool name, call id, permission id, `task_id`, timestamps. | Pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| OCP-2 | `chat.message`: the event and its ids are kept; content and parts are dropped. | Pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| OCP-3 | `tool.execute.before`: CAP-4 fields only; for `task`, the subagent type and `description` (`summary` only, at most 120 characters). `tool.execute.after` output is dropped. | Pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| OCP-4 | Session titles, question text and permission text are dropped. Everything else dropped. | | [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |

**OpenCode db (`OCD`)**.

**Locations:** OpenCode's local database file.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| OCD-1 | Kept: `session` `id`, `parent_id`, project, time columns. | Column names, db location: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| OCD-2 | `title` is never selected by the poll; display-only under TITLE-3. | | [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| OCD-3 | Everything else dropped: every other column is never selected. | | [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |

**herdr screen (`HRD`)**.

**Locations:** `herdr agent list` output and herdr's local socket.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| HRD-1 | Kept: `agent_session.value`, `agent_status` (FLD-8), `pane_id`, `workspace_id`. | Socket: pending S10 ([#16](https://github.com/SofianeToumert/swarmalade/issues/16)) | [#61](https://github.com/SofianeToumert/swarmalade/issues/61) |
| HRD-2 | Everything else dropped, pane and workspace names included (PD13). | | [#61](https://github.com/SofianeToumert/swarmalade/issues/61) |

**Process scan (`PSC`)**.

**Locations:** the OS process table; no files.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| PSC-1 | Kept: pid, parent pid, process start time, cwd, and the agent kind (`AgentKind`, FLD-6) derived from the executable. The raw executable name is not kept (PD6). | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PSC-2 | The executable name and command-line arguments may be matched in memory to tell the agent kind; they are never persisted or displayed (arguments can hold a prompt). PD6. | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PSC-3 | The scan's process query is built from an explicit list of attributes: pid, parent pid, start time, executable, cwd, and the command line for PSC-2's in-memory match. It never requests environments, user names, uids, memory or open files; a test asserts the list. | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PSC-4 | Everything else dropped: other processes' environments, user names and uids are never read. | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |

**Shim environment (`ENV`)**.

**Locations:** the shim's own environment and its parent process chain.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| ENV-1 | Kept: `HERDR_PANE_ID`. `HERDR_ENV` is read only to trigger the herdr report (OUT-1). `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS` is read in memory by the shim only for CLH-1's teammate indicator and is never kept. Tests inject the environment and never read the real process environment (AGENTS.md determinism). | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| ENV-2 | Kept: the parent process chain's pids and start times (FLD-2), for ownership (states.md PROC-9). | Codex hosts: pending S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#52](https://github.com/SofianeToumert/swarmalade/issues/52) |
| ENV-3 | Everything else dropped: no other environment variable is read into the envelope. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |

## Prompt titles

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| TITLE-1 | `show_prompt_titles` defaults to false. Only the user's config sets it; swarmalade never writes it. | | [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| TITLE-2 | While titles are not shown, no code path extracts, retains or displays a provider title or name. JSON parsers (registry files, rollout lines) may see those bytes but discard them. Database polls never select those columns (RO-3). | | [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| TITLE-3 | While titles are shown, the interactive TUI reads them live from the source for display only, into the node's in-memory sensitive title field, which cannot be serialized ([#18](https://github.com/SofianeToumert/swarmalade/issues/18)). It reads only Codex `title`, OpenCode `title` and the Claude registry `name`; never `first_user_message` or `preview` (RO-3, CXD-2). Terminal control characters (Terms) are removed from a title when it is rendered (PD25). | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#26](https://github.com/SofianeToumert/swarmalade/issues/26), [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| TITLE-4 | Titles are never written to any persisted artifact (Terms) or output. Committed repo files are HYG-3's case. | | [#31](https://github.com/SofianeToumert/swarmalade/issues/31), [#58](https://github.com/SofianeToumert/swarmalade/issues/58) |
| TITLE-5 | `P` toggles title display only when TITLE-1's setting is true. The TUI starts with the config value and the toggle is not saved (PD7). | | [#30](https://github.com/SofianeToumert/swarmalade/issues/30), [#66](https://github.com/SofianeToumert/swarmalade/issues/66) |
| TITLE-6 | With titles hidden, labels come only from kept fields: agent type, role, nickname or short id. A Claude root is `<project>·<short sid>`. | | [#58](https://github.com/SofianeToumert/swarmalade/issues/58), [#26](https://github.com/SofianeToumert/swarmalade/issues/26) |
| TITLE-7 | The detail pane shows only kept fields, plus the title while titles are shown; never prompts, tool inputs, outputs or transcript content. | | [#66](https://github.com/SofianeToumert/swarmalade/issues/66) |
| TITLE-8 | Non-interactive commands (`status`, `doctor`, `replay`, `herdr report`, `demo --bench`) never read titles, whatever the config. | | [#31](https://github.com/SofianeToumert/swarmalade/issues/31), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| TITLE-9 | The sensitive title type has a `Debug` that prints a fixed redaction marker and no `Display`; the TUI renders it only through an explicit accessor. PD26. | | [#18](https://github.com/SofianeToumert/swarmalade/issues/18) |

## Errors and diagnostics

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| ERR-1 | Each `shim-errors.log` record holds exactly `{ts, agent, event_name, error_code, input_len}`. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 4) | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| ERR-2 | `error_code` comes from a closed set (`input_too_large` and `input_timeout`, SHIM-2, and `panic`, SHIM-6, included). Parser, IO and SQLite error messages are never written, because they can quote input or paths. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#53](https://github.com/SofianeToumert/swarmalade/issues/53) |
| ERR-3 | `event_name` is written only if it is one of the agent's known hook event names, else `unknown`: the payload is untrusted. PD11. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| ERR-4 | `input_len` is the total number of stdin bytes the shim consumed, including bytes discarded past the 8 MiB cap (a 10 MiB payload records 10 MiB), not the number parsed. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| ERR-5 | `shim-errors.log` is bounded at 64 KiB, best-effort per writer: a shim checks the file size and, only if it is under 64 KiB, appends its record in one `O_APPEND` write. Concurrent shims can each pass the check, so the file can exceed 64 KiB by at most one record per concurrent shim; an ERR-1 record is under 256 bytes. Once the bound is reached, new records are dropped until the prune removes the file (STORE-5). PD30. | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| ERR-6 | Every other diagnostic (adapter `Unavailable` reasons, header indicators, `doctor`, `hooks status`) uses codes too, and prints paths under the home directory as `~/...` (PD14). Paths outside the home directory, and cwd, project and branch values, print raw: review the output before sharing it. Every terminal control character (Terms) in a printed path or value is escaped (as `\u{1b}`), never printed as is (PD25). Installer and CLI errors follow INST-9. | | [#31](https://github.com/SofianeToumert/swarmalade/issues/31), [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#55](https://github.com/SofianeToumert/swarmalade/issues/55) |
| ERR-7 | The TUI and CLI panic hook restores the terminal and prints only a fixed code (`panic`) and the swarmalade version, never the panic message or payload, which can quote data. PD26. | | [#30](https://github.com/SofianeToumert/swarmalade/issues/30), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |

## Storage and retention

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| STORE-1 | swarmalade writes only under `~/.local/state/swarmalade/` (PD17), plus, on explicit `hooks install`, `hooks uninstall` and restore from a backup (INST-2): adding or removing its own hook entries, writing back a restored config file, copying or removing the OpenCode plugin file, and the installer's temp files (INST-3). It never writes its config. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#28](https://github.com/SofianeToumert/swarmalade/issues/28), [#56](https://github.com/SofianeToumert/swarmalade/issues/56) |
| STORE-2 | Every writer (shim, OpenCode plugin, TUI, `status`, installer) creates directories with mode 0700 and files with mode 0600, at creation time. `doctor` reports wider modes. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 5) | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#56](https://github.com/SofianeToumert/swarmalade/issues/56), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| STORE-3 | Log retention is 7 days, applied per daily segment (UTC date, PD9): a segment is deleted at the first prune after its day ended more than 7 days ago. Every event younger than 7 days is kept. Because whole days are deleted and pruning is opportunistic (STORE-4), an event can stay up to 8 days, plus the time until the next prune runs. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23) |
| STORE-4 | Prune runs at TUI and `status` startup and from the shim, at most once per hour (gated by the `events/.last-prune` mtime, PD18). With no swarmalade run and no hook firing, old segments stay until the next run. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| STORE-5 | The same prune deletes `shim-errors.log` as a whole once its oldest record is more than 7 days old; records are never rewritten in place, so younger records in the same file go with it (PD10, PD30). | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |
| STORE-6 | swarmalade never copies, syncs or exports the log. `replay` reads a log path the user gives. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| STORE-7 | The same prune deletes installer backups, whole files only, per INST-6 (PD16). | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#27](https://github.com/SofianeToumert/swarmalade/issues/27) |
| STORE-8 | A writer that opens an existing state directory or file whose mode is wider than STORE-2's tightens it on the open descriptor (`fchmod`) before writing; if that fails, it does not write there. `doctor` reports every wider mode it finds. PD27. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| STORE-9 | State files and directories under `~/.local/state/swarmalade/` are opened without following a symlink at the final component (`O_NOFOLLOW`); a symlink in their place is neither followed nor written through, and the write is skipped (the shim records an ERR-1 code). | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#24](https://github.com/SofianeToumert/swarmalade/issues/24) |

## Network

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| NET-1 | No network I/O: no TCP, UDP, DNS or HTTP. The only socket is herdr's local Unix socket. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 5) | Socket discovery: pending S10 ([#16](https://github.com/SofianeToumert/swarmalade/issues/16)) | [#61](https://github.com/SofianeToumert/swarmalade/issues/61), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| NET-2 | No telemetry, analytics, crash reporting or update checks. ([#7](https://github.com/SofianeToumert/swarmalade/issues/7) acceptance item 5) | | [#24](https://github.com/SofianeToumert/swarmalade/issues/24), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) (no network code paths) |
| NET-3 | The only external programs run are `herdr` (agent list, agent focus, metadata reports) and swarmalade itself (the detached report). | | [#61](https://github.com/SofianeToumert/swarmalade/issues/61), [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| NET-4 | Network client crates are banned from the dependency tree through `cargo deny`. PD15. NET-2 does not rest on it: NET-2's own tests stand whether or not this rule lands. | | Proposed: add to [#90](https://github.com/SofianeToumert/swarmalade/issues/90) (today it covers licences, advisories, duplicates and MSRV only) |

## Outputs

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| OUT-1 | herdr tokens (`sw_work`, `sw_you`, `sw_wait`, `sw_age`, `sw_sub`) carry counts, state glyphs and the report age only: no labels, ids, paths or text. From the shim they are sent only by the detached report (SHIM-4, SHIM-5). | | [#74](https://github.com/SofianeToumert/swarmalade/issues/74) |
| OUT-2 | `status --json` holds only fields the active mode allows in a new record (MODE-3, MODE-8), never titles. | | [#31](https://github.com/SofianeToumert/swarmalade/issues/31), [#58](https://github.com/SofianeToumert/swarmalade/issues/58) |
| OUT-3 | `status --line` holds counts and glyphs only, matching OUT-1. | | [#77](https://github.com/SofianeToumert/swarmalade/issues/77) |
| OUT-4 | `demo`, `demo --bench` and README captures use synthetic scenario data only. | | [#32](https://github.com/SofianeToumert/swarmalade/issues/32), [#72](https://github.com/SofianeToumert/swarmalade/issues/72), [#89](https://github.com/SofianeToumert/swarmalade/issues/89) |
| OUT-5 | `ui.json` holds only enumerated preferences (motion, show-done, layout, project, kind and state filters); no free text, so no text filter and no title (PD8). | | [#30](https://github.com/SofianeToumert/swarmalade/issues/30), [#65](https://github.com/SofianeToumert/swarmalade/issues/65) |

## Installer boundary

The lossless installer operations of [#27](https://github.com/SofianeToumert/swarmalade/issues/27) and [#28](https://github.com/SofianeToumert/swarmalade/issues/28) handle the user's own agent
config bytes. Those bytes are not captured data, so MODE, FLD, NEVER and CAP
do not apply to INST-2 to INST-4; these rules bound them instead.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| INST-1 | `install-manifest.json` is not in the boundary: it holds only, per entry, the file path, event, matcher, exact command and the entry's byte hash, plus the absolute `herdr` path resolved at install (SHIM-5, PD23), and NEVER applies to it. | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27) |
| INST-2 | Backups: byte copies of an agent config file taken before each write, in `backups/` (0700). Each backup is created as a new file with explicit mode 0600, `O_CREAT`, `O_EXCL` and `O_NOFOLLOW`, then the bytes are written; never a mode-preserving copy. Nothing reads them except restore; nothing logs or prints their content. | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#28](https://github.com/SofianeToumert/swarmalade/issues/28) |
| INST-3 | Atomic-write temp files: named with the prefix `.swarmalade-tmp-`, created 0600 with `O_EXCL` and `O_NOFOLLOW` in the target config's own directory (required for the rename), given the target's permission bits just before the rename so the install never changes them, and deleted on every handled abort, conflict or error. A temp file left by a crash or kill is removed by the next install, uninstall or restore, and `doctor` reports it. PD31. | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |
| INST-4 | The install and `--dry-run` diff goes to the invoking terminal's stdout only, never to a file, the log or the error log. It is a unified diff of swarmalade's own change with at most 3 lines of context (PD21). Masking covers every byte swarmalade did not author, changed lines included, and its scope is everything outside swarmalade's own entries: other tools' entries inside a shared hooks table are masked too. A context line that is pure structure (brackets, punctuation, key names) keeps its brackets and punctuation, keeps a key name only if it is unquoted and on the fixed schema list of that config format (such as `hooks`, `PreToolUse`, `matcher`, `command`), prints every other key as `***`, quoted keys included (`[projects."***"]`), and prints each value as `***`; any other context line (an array element, a continuation of a multi-line string, a comment) prints as `***` whole. A changed line that holds bytes swarmalade did not author (a minified one-line JSON file, a comma added to a neighbour's line) is not printed raw: the diff shows a semantic summary of the change instead, such as `add entry to hooks.PreToolUse`. When stdout is not a TTY, no context lines are printed. [#28](https://github.com/SofianeToumert/swarmalade/issues/28)'s "byte-exact" applies to the bytes written, not to the displayed diff. PD28. | | [#28](https://github.com/SofianeToumert/swarmalade/issues/28) |
| INST-5 | The installer reads agent configs only to edit swarmalade's own hook entries; no config value reaches the log. Codex `[hooks.state]` is read for trust status only, and `trusted_hash` is never written. | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#55](https://github.com/SofianeToumert/swarmalade/issues/55) |
| INST-6 | A backup is deleted once older than 7 days unless it is the newest backup of its config file, which stays as the restore point (STORE-7, PD16, user decision). Backups therefore outlive an uninstall that keeps the state directory, which INST-7 tells the user. | | [#23](https://github.com/SofianeToumert/swarmalade/issues/23), [#27](https://github.com/SofianeToumert/swarmalade/issues/27) |
| INST-7 | After a successful uninstall, `hooks uninstall` asks whether to delete swarmalade's state directory (event log, error log, backups, `ui.json`, manifest, stamps and locks). The default answer is no; `--yes` does not answer it, and without an interactive answer nothing is deleted. Whenever the state directory is not deleted (answer no, `--yes`, or no interactive terminal), uninstall prints the state directory's path (as `~/...`) and says that it holds config backups that may contain secrets (INST-6). The config file is never deleted. PD29, user decision. | | [#28](https://github.com/SofianeToumert/swarmalade/issues/28) |
| INST-8 | The hook command that `hooks install` writes makes the agent see exit status 0 and no output, whatever the shim does, a runtime abort or death by a signal included (SHIM-1, SHIM-6, PD26). The command is the shell script `{ <shim> <args>; } >/dev/null 2>&1; exit 0`. When the agent runs the hook command through a shell, it is that string; when it runs an argument list without a shell, the list is `/bin/sh`, `-c` and that string. The braces matter: the redirection covers the shell's own report of a child killed by a signal, which a plain `<shim> >/dev/null 2>&1` lets through to the shell's stderr. `exec` is never used, because it replaces the shell and `exit 0` would never run. The shim's path and arguments are quoted for the shell. The manifest records this exact command (INST-1). OpenCode runs no hook command; CAP-6 covers its plugin. | Claude hook command form: to confirm in [#27](https://github.com/SofianeToumert/swarmalade/issues/27); Codex hook command form: to confirm in [#55](https://github.com/SofianeToumert/swarmalade/issues/55) | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#28](https://github.com/SofianeToumert/swarmalade/issues/28) |
| INST-9 | Installer and CLI errors (`hooks install`, `hooks uninstall`, restore from a backup, and any config parse error, swarmalade's own config included) print a closed-set code, the file path per ERR-6 (`~/...` under the home directory) and at most a line and column; never a parser message or a source snippet, which can quote config values or secrets (ERR-2). | | [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#28](https://github.com/SofianeToumert/swarmalade/issues/28), [#31](https://github.com/SofianeToumert/swarmalade/issues/31) |

## Public-repo hygiene

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| HYG-1 | Scanned: root `README*` and `*.md` files, `docs/`, `examples/`, `.github/`, every `tests/fixtures/` and `scenarios/` directory at any depth (such as `crates/<crate>/tests/fixtures/`), and every `snapshots/*.snap`. `target/`, `.git/` and `node_modules/` are never entered, at any depth, and symlinks are never followed: not at the final component, and not at any component of a scanned directory's path (a symlinked `tests/` does not reach `tests/fixtures/`). Every file is read as bytes. A file that starts with a SQLite header (`SQLite format 3` and a NUL byte) or gzip, zstd or zip magic fails, whatever its extension. Every other file is scanned as text, invalid UTF-8 replaced; only files with a binary image extension (`png`, `gif`, `jpg`, `jpeg`, `webp`, `ico`, `avif`, `bmp`, any case) are skipped. SVG is text and is scanned. | | `xtask/tests/hygiene.rs` |
| HYG-2 | The scan fails on macOS home paths (`/Users` followed by `/`), Windows home paths (`Users` between two backslashes, any case, escaped or not), `/home/<user>` paths whose user is not `dev` (the user name is the first segment that is neither empty nor `.`, so a doubled `/` or a `.` segment cannot hide the user name, taken up to `/`, a quote, a backslash, whitespace or the end, with trailing prose punctuation stripped; only `dev` and the placeholder `<user>` pass, and a `..` segment fails), email addresses, the two Codex `creator_*` account id field names (no other account fields are detected), the token prefixes `sk-`, `ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_`, `github_pat_` and `toolu_` (except `toolu_test`) at a word start followed by a word character, and free-text keys (`title`, `description`, `task_description`, `task_subject`, `summary`, `message`, `name`, `preview`, `first_user_message`, `prompt`, `content`, `text`, `tool_input`, `tool_response`, `command`, `error`, `transcript_path`, `last_assistant_message`, `stdout`, `stderr`, `old_string`, `new_string`, `pattern`, `query`, `url`, `output`) whose non-empty string value does not start with `demo:`. Payload containers: the object or array value of a free-text key or of `payload`, `arguments` or `input` is walked at every depth, and every string leaf in it must be empty or start with `demo:` unless its own key (the nearest enclosing member key) is structural: `type`, `kind`, `role`, `status`, `id`, `ts`, `timestamp`, `tool_name`, `subagent_type`, `agent_type`, `hook_event_name`, `cwd`, or a key ending `_id` (`name` is not structural). In JSON, a bare token in a container that is not `true`, `false`, `null`, a number or a `...` placeholder fails too. A string value of `payload`, `arguments` or `input` passes only if it starts with `demo:`, is empty, or is escaped JSON that fills the whole string and passes the same walk. Keys match case-insensitively, with camelCase and kebab-case read as snake_case (`firstUserMessage`, `Title`). Checked keys: quoted JSON keys and JSON keys escaped inside a string (`\"command\":\"demo: x\"`) in every file; unquoted keys in `.toml` files (`key = "..."`, with single-quoted and triple-quoted strings, after TOML's trimming of a leading newline and of a line-ending backslash) and `.snap` files; and, inside a fixtures, scenarios, snapshots or examples directory (never under `.github/`), in `.yaml` and `.yml` files read like `.snap`, and in `.js`, `.ts`, `.mjs` and `.json5` files (`key: '...'`, with backtick template literals read as strings). Wherever unquoted keys are checked, single-quoted keys are too (`'title': ...`, `'title' = ...`). Every byte order mark (U+FEFF) is dropped before keys are read, so it shifts no key's column. In `.snap` and YAML files, Rust `Debug` wrappers (`Some(`, any `Ident(`, a struct name before `{`) and the whitespace around them are skipped before the value, and an unquoted plain scalar (`summary: real words`) or the first line of a literal or folded block scalar must start with `demo:` unless it is a number, `null`, `~`, `true`, `false` or `None`. A checked key followed by a nested YAML block is a payload container too: the lines indented deeper than the key, and `- ` items at its column, are walked with the same leaf rule (a leaf's key is the nearest enclosing mapping key), and a block scalar in it is checked by its first line. Inside a YAML flow container (`[a, b]`, `{k: v}`), a plain scalar is a string leaf: it passes only if it starts with `demo:`, is a literal, a number or `~`, or is what Rust `Debug` prints bare (a name before `(` or `{`, or a whole entry that is one identifier starting with an upper-case letter, such as `None`). There, a quote opens a quoted scalar only at the start of a scalar (`it's` is one plain scalar), and a `,` ends a flow entry: an entry after a `key: value` entry inherits no key, its leaves being checked as under a non-structural key (`[type: x, real words]` fails). Inside a container, a comment is skipped to the end of its line: in TOML from any `#` outside a string, in YAML from a `#` after whitespace. In script files, a `//` comment (to the end of its line) or a `/* ... */` comment outside a string is skipped inside a container and between a key, its `:` and its value. A TOML value that is a container is read to its end, leak or not, before the next line is read as a key or header. In `.toml` files, a `[table]` or `[[table]]` header whose path holds a checked key makes every value up to the next header a leaf of that container, and so does a dotted key (bare or quoted segments) with a checked key before its last segment (`tool_input.cmd = ...`), anywhere: at the top level, under any header, or inside an inline table or array; each leaf is checked under its last key segment. In `.snap` files only, the `content` field of a ratatui `Buffer` in its exact `Debug` shape is exempt, its rows being rendered cells: `Buffer {`, then the first field `area: Rect { x: N, y: N, width: W, height: H },` (W and H above 0), then `content: [` holding exactly H single-line quoted rows, each followed by `,` and holding W characters (fewer only when ratatui's `// hidden by multi-width symbols` comment follows the row), then `],` and `styles: [`. Any other shape is checked like any `content` value, and a row holding a multi-character grapheme fails the width check. TUI snapshots should prefer the `TestBackend` `Display` form to the `Buffer` `Debug` form. `null`, numbers and booleans pass at their own key. In scripts, a tagged template literal (`dedent` or `String.raw` before a backtick) is read as a string. Known gaps, covered by the HYG-3 review duty: a backslash-escaped single quote inside a single-quoted script string, a backtick nested inside a `${}` template expression, a comment between a key and its value in TOML or YAML, inline payload literals in `.rs` sources, and files outside the scanned directories. | | `xtask/tests/hygiene.rs` |
| HYG-3 | Committed repo files (fixtures, snapshots, scenarios, docs, examples) are synthetic: `/home/dev/...` paths, fake ids, `demo:` free text. They are not persisted artifacts (Terms); this rule, not NEVER or TITLE-4, governs them. The scanner cannot prove a value is synthetic, so this is partly a review duty. | | `xtask/tests/hygiene.rs` (partial), review |
| HYG-4 | A captured payload goes through `cargo xtask scrub-fixture` before it is committed. Until [#29](https://github.com/SofianeToumert/swarmalade/issues/29) ships `scrub-fixture`, a payload is scrubbed by hand to HYG-3 and checked in review. | | [#29](https://github.com/SofianeToumert/swarmalade/issues/29) |
| HYG-5 | The test is never weakened to pass. `SWARMALADE_HYGIENE_EXTRA` adds local patterns. | | `xtask/tests/hygiene.rs` |
| HYG-6 | Screenshots and GIFs come from `swarmalade demo` only. | | [#89](https://github.com/SofianeToumert/swarmalade/issues/89) |

## Outside this contract

- State and merge rules: `docs/states.md` ([#6](https://github.com/SofianeToumert/swarmalade/issues/6)).
- Hook entry ownership, Codex trust positions, uninstall: `docs/hooks.md` ([#91](https://github.com/SofianeToumert/swarmalade/issues/91)) and [#27](https://github.com/SofianeToumert/swarmalade/issues/27), [#28](https://github.com/SofianeToumert/swarmalade/issues/28), [#55](https://github.com/SofianeToumert/swarmalade/issues/55).
- SQLite open, reopen and backoff: S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15)) and [#53](https://github.com/SofianeToumert/swarmalade/issues/53).
- herdr sidebar syntax: S10 ([#16](https://github.com/SofianeToumert/swarmalade/issues/16)) and `docs/herdr.md` ([#76](https://github.com/SofianeToumert/swarmalade/issues/76)).

## Pending markers

| Marker | Issue | What it settles | Rules |
|---|---|---|---|
| S2 | [#9](https://github.com/SofianeToumert/swarmalade/issues/9) | The summary of a structured SendMessage message (authorship not established in `-p`) | MODE-6 |
| S3 | [#10](https://github.com/SofianeToumert/swarmalade/issues/10) | Notification types, permission outcomes | FLD-8, CAP-5, NEVER-4, CLH-5, CLH-6, CLH-7 |
| S4 | [#11](https://github.com/SofianeToumert/swarmalade/issues/11) | Registry fields and `shell` status, `revivedAt` | FLD-8, CLR-1, CLM-1 |
| S6 | [#13](https://github.com/SofianeToumert/swarmalade/issues/13) | Background Bash, task fields, jobs, explicit-wait targets | CAP-4, CLH-4, CLH-8, CLH-11, CLX-1 |
| S7 | [#14](https://github.com/SofianeToumert/swarmalade/issues/14) | Codex parent signal, `source` shape, result-returned event, `agent_path`, edges, hosts | FLD-8, CXH-3, CXD-1, CXD-3, CXR-1, CXR-2, ENV-2 |
| S8 | [#15](https://github.com/SofianeToumert/swarmalade/issues/15) | SQLite read-only open and sidecars | RO-2 |
| S9 | [#51](https://github.com/SofianeToumert/swarmalade/issues/51) (M2) | OpenCode payloads, `session` columns, db location | MODE-6, CAP-4, OCP-1, OCP-2, OCP-3, OCD-1 |
| S10 | [#16](https://github.com/SofianeToumert/swarmalade/issues/16) | herdr socket discovery | NET-1, HRD-1 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | Claude turn ids (whether `prompt_id` is one), the failure code set | CLH-2, CLH-12, FLD-8, CAP-5, CLH-5 |
| to confirm | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | Claude subagent meta file location | CLM-1 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | Teammate modes other than in-process (tmux, split panes, separate processes): whether their events carry an `agent_id` or a `teammate_name` or `team_name` key; confirmation would let CLH-1 remove its environment test and keep the lead's `--agent` type in team sessions | CLH-1 |
| to confirm | [#27](https://github.com/SofianeToumert/swarmalade/issues/27) | Whether Claude runs hook commands through a shell (INST-8 form) | INST-8 |
| to confirm | [#55](https://github.com/SofianeToumert/swarmalade/issues/55) | Whether Codex runs hook commands through a shell or as an argument list (INST-8 form) | INST-8 |
| to confirm | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | Codex `wait` tool name; whether any Codex field is agent-written | CXH-4, MODE-6, CXH-2 |

S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)) settled: CLH-1 (the four events that carry the subagent fields, and the observed subagent id shape), CLH-10 (retired), CLM-1 (agent id form, `parentAgentId`), CLM-2 (the description matches the call's; agent-written status stays with S2).

S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) settled: MODE-6 (Agent and meta `description`; the SendMessage summary first-line rule), CAP-4 and CLH-4 (field names, recipient form), CAP-7 (recipients, root `agent_type`), CLH-1 (root `--agent` `agent_type`, teammate ids, the subagent id shape for every kind observed), CLH-9 (names dropped), CLH-12, CLH-13 and PD34 (new), CLM-1 and CLM-2, CLX-1 (team file locations, nothing read), PD32.

Spike S5 (async hooks and ordering, [#12](https://github.com/SofianeToumert/swarmalade/issues/12)) settles no privacy rule.

## Decisions

Decisions taken where the issues are silent, cited as `PDn` in the rules
above. Like rule IDs, they are never renumbered.

| ID | Decision | Rules |
|---|---|---|
| PD1 | Closed-set values (enums, booleans, bounded numbers) are structural: kept in both modes, though the `ids` list of [#7](https://github.com/SofianeToumert/swarmalade/issues/7) does not name them | FLD-8, MODE-2 |
| PD2 | An absent config file, or one without a `privacy` key, gives `summary`; a config file that is present but cannot be read or parsed, or an unknown `privacy` value, acts as `ids` (fail closed) | MODE-1, MODE-10 |
| PD3 | Truncation counts Unicode scalar values, cuts at a character boundary and appends nothing | MODE-5 |
| PD4 | A field is agent-written (MODE-4) only once its spike confirms it; until then it is dropped | MODE-6 |
| PD5 | The mode applies at write time: older records are not rewritten, displays hide their text in `ids` mode, retention removes it (user decision) | MODE-7, MODE-8 |
| PD6 | Process executable names and command lines are matched in memory only, to tell the agent kind | PSC-1, PSC-2 |
| PD7 | The `P` toggle exists, starts from the config value and is not saved | TITLE-5 |
| PD8 | `ui.json` holds only enumerated preferences, no free text | OUT-5 |
| PD9 | Segments are dated in UTC; a segment goes once its day ended more than 7 days ago | STORE-3 |
| PD10 | The 7-day retention also covers error log records, removed with the whole file once its oldest record is older than 7 days | STORE-5 |
| PD11 | The error log's `event_name` comes from the known event list, else `unknown` | ERR-3 |
| PD12 | Claude transcripts are never read | RO-4 |
| PD13 | herdr pane and workspace names are dropped | HRD-2 |
| PD14 | Diagnostics print home paths as `~/...`; other paths and cwd, project and branch values print raw | ERR-6 |
| PD15 | Network client crates are banned through `cargo deny` (scope to add to [#90](https://github.com/SofianeToumert/swarmalade/issues/90)) | NET-4 |
| PD16 | Installer backups are deleted after 7 days, except the newest backup of each config file, which stays as the restore point (user decision) | INST-6, STORE-7 |
| PD17 | State lives under `~/.local/state/swarmalade/` and config at `~/.config/swarmalade/config.toml` ([#23](https://github.com/SofianeToumert/swarmalade/issues/23) says only "the user state dir") | STORE-1 |
| PD18 | The hourly shim prune is gated by the mtime of `events/.last-prune` | STORE-4 |
| PD19 | Structural length and charset limits: identifiers 128 bytes without whitespace, tool names 128 bytes of `[A-Za-z0-9_.:-]`, agent type, role and nickname 64 characters on one line | FLD-1, FLD-5, FLD-6 |
| PD20 | A value that does not fit its kind is dropped, never stored raw or truncated | FLD-9, FLD-4 |
| PD21 | The install diff is a unified diff with at most 3 lines of context | INST-4 |
| PD22 | `privacy` is read once per shim invocation, once at the start of each non-interactive command, and by long-lived writers before each record write when the config file's mtime or size changed; at a read point an absent config gives `summary`, an unreadable or unparsable one `ids` | MODE-10 |
| PD23 | The shim's `herdr` path is resolved once by `hooks install` and recorded in the manifest, never taken from the hook's `PATH` | SHIM-5, INST-1 |
| PD24 | The shim's stdin budget is 64 MiB and 2 s from start | SHIM-2 |
| PD25 | Terminal control characters (Terms) are removed from MODE-4 text wherever it is extracted and again on read, and from titles at render; a location that holds one is dropped; a diagnostic escapes them | FLD-10, FLD-11, TITLE-3, ERR-6 |
| PD26 | Panics are silent: the shim records code `panic` and exits 0, the title type has a redacting `Debug` and no `Display`, and the TUI and CLI print only a fixed code. Aborts the shim cannot catch are silenced, and their status turned into 0, by the installed hook command, so the agent always sees status 0 and no output | SHIM-6, TITLE-9, ERR-7, INST-8 |
| PD27 | Wider modes on existing state paths are tightened before writing; if that fails, the writer does not write there | STORE-8 |
| PD28 | The install diff masks every byte outside swarmalade's own entries, changed lines included: structure lines keep brackets, punctuation and only unquoted key names on a fixed schema list, with every other key (quoted keys included) and every value as `***`, other lines print as `***` whole, a changed line holding foreign bytes becomes a semantic summary, and no context is printed when stdout is not a TTY | INST-4 |
| PD29 | `hooks uninstall` offers to delete swarmalade's state directory after a successful uninstall; default no (user decision) | INST-7 |
| PD30 | The error log bound is best-effort per writer (size check, then one `O_APPEND` write); the prune deletes the whole file | ERR-5, STORE-5 |
| PD31 | Installer temp files carry the `.swarmalade-tmp-` prefix; the next install, uninstall or restore removes stale ones, and `doctor` only reports them ([#31](https://github.com/SofianeToumert/swarmalade/issues/31): `doctor` reads only) | INST-3 |
| PD32 | Capture verifies the recipient against an earlier subagent id in the same session before writing and drops ambiguous recipients (CAP-4). Readers independently repeat the earlier-record check (CAP-7). S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) saw recipients as subagent ids, teammate names, `main` and other names. Only verified subagent ids may be kept. Teammate and team names are never recipients (CLH-9, NEVER-2) | CAP-4, CAP-7, CLH-4 |
| PD33 | Claude subagent meta `parentAgentId` is kept as a structural id: spike S1 on [#8](https://github.com/SofianeToumert/swarmalade/issues/8) observed it as an agent id of the CLH-1 subagent id shape, not free text. It is kept only when it passes FLD-1 and has that shape (`a` followed by exactly 16 lowercase hex characters), which holds no prompt, name or title; any other value is dropped. Its use is states.md REL-7 (user decision) | CLM-1, CAP-7 |
| PD34 | The Claude delegation outcome (`launched`) and SendMessage outcome (`send_outcome`) are closed-set codes the shim derives in memory from one allowlisted `tool_response` value, not semantic events emitted at capture: the capture boundary stays allowlist-only and the mapping stays replayable from the log | CLH-13, CLH-5, CAP-1, FLD-8, NEVER-4 |

Last updated: 2026-12-13, issue [#9](https://github.com/SofianeToumert/swarmalade/issues/9).
