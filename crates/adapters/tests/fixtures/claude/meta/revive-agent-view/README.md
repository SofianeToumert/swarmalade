# Claude subagent meta fixture: revive-agent-view

Hand-built synthetic stand-in for one spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11))
scenario on Claude Code 2.1.347 (`--bg` sessions report 2.1.348, see `bg`), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal. The step order, key layout, JSON types and
closed-set values follow what S4 recorded; every value is synthetic. Ordering classes
(`ordered`, `indeterminate`) are those of the S4 timing model: a 50 ms registry poll, a 100 ms meta
poll, and hook intervals on the same monotonic clock.

- A background subagent finishes (`finished: true`). The user opens it from `/tasks` ("earlier in this session") and types a message to it in its own view: the meta is replaced with `revivedAt` (epoch ms, the time of that message) and **without** `finished`, `indeterminate` against the second `SubagentStart` (about 35 ms; `ordered` before it in `stop-and-revive`); a second replace keeps `revivedAt`. The revived run ends with `SubagentStop` and a replace with `finished: true` that keeps `revivedAt`.
- Between the finish and the revival, a root turn (`UserPromptSubmit`, `Stop`; the user typed `/tasks` at the prompt) leaves the meta unchanged.
- So `revivedAt` marks a user message typed straight to a subagent; SendMessage revivals (`revive-sendmessage-*`, `revive-resume`) and session resume or fork never write it.
- Recorded hooks left out of `hooks.jsonl` (with their timeline steps): the subagent's own tool hooks in each run: its Bash `PreToolUse` and `PostToolUse` (`sleep`) and a `PreToolUse` and `PostToolUse` pair next to the root `UserPromptSubmit`, for a tool whose name is outside the S4 capture's closed set (not recorded); and the closing `SessionEnd` (`prompt_input_exit`) after the last step.
- `timeline.jsonl`: one line per observed step, in order: `seq`, `dt_ms` (since launch), `source` (`registry`, `meta`, `hook`, `process`), `op` (`present` for a file already there at launch, `create`, `modify`, `replace` (a new inode), `delete`, `hook`, `signal`, `exit`), `path` relative to this directory, and `doc` (the file as written) or `hook_line` (1-based line of `hooks.jsonl`).
- `hooks.jsonl`: one hook payload per line, in S3's format. Internal-agent `SubagentStop` records (S3's `demo-internal`) are left out; the `permissions/` fixtures show them.
- `sessions/<pid>.json` and `projects/-home-dev-demo/<session id>/subagents/agent-<id>.meta.json`: the files present at the end. A file the timeline deletes is absent; a crash leaves its stale file.
- Ids are fake and continue the S1 to S3 sequences (sessions from `...8000-000000000035`, prompts from `...9000-000000000059`, tool ids from `toolu_test96`, agents from `a000000000000d03e`); pids are synthetic, from 43101; `procStart` uses the observed form (`Tue Jan  6 09:00:00 2026`: UTC, C locale, space-padded day); epoch-ms numbers sit around 2026-01-06T09:00:00Z.
- Reconstruction rule (`demo:` encoding): registry `name` and every `formerNames[]` entry are free text, written `demo:` plus the value, and never stripped; so are `tmux` and `waitingFor` (their values can hold user text) and every hook free-text value, as in the S3 fixtures. Meta booleans earlier fixtures alias stay `demo_key_<n>`; `stoppedByUser` and `revivedAt` keep their names. Closed-set values (`status`, `kind`, `entrypoint`, `nameSource`, `pidDomain`, `peerFeatures[]`, `SessionStart` `source`, `SessionEnd` `reason`) are written as recorded, without `demo:`.
- Leak tests for dropped registry text (`docs/privacy.md` CLR-2) use the plain tokens `demo-leak-name` (inside `name`) and `demo-leak-former-name` (inside `formerNames`), as substrings, in every serialized output and log.
- The sibling `<pid>.<64 hex>.key` file is deliberately not committed (S4 saw none in its scratch config): [#26](https://github.com/SofianeToumert/swarmalade/issues/26) tests create one in a temp dir to prove it is never opened (RO-6).
- Paths sit under `/home/dev/`.
- Source: S4 O25c.
