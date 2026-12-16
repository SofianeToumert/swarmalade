# Claude subagent meta fixture: revive-resume

Hand-built synthetic stand-in for one spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11))
scenario on Claude Code 2.1.347 (`--bg` sessions report 2.1.348, see `bg`), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal. The step order, key layout, JSON types and
closed-set values follow what S4 recorded; every value is synthetic. Ordering classes
(`ordered`, `indeterminate`) are those of the S4 timing model: a 50 ms registry poll, a 100 ms meta
poll, and hook intervals on the same monotonic clock.

- `/exit` while a background subagent runs; the dialog's "exit and stop tasks": the meta stays unfinished (no `finished`, no `stoppedByUser`), and no `SubagentStop` fires.
- `claude --resume` of the session, three times (the first two runs exit with `/exit`): each gives `SessionStart` (`source` `resume`) and no revival: the meta is unchanged and the view reports the subagent did not finish before the previous session ended.
- A SendMessage from the resumed session then revives it: a second `SubagentStart` (same id), a meta replace still without `finished`, and at its `SubagentStop` a replace with `finished: true`. `revivedAt` is never written on this path either.
- Recorded hooks left out of `hooks.jsonl` (with their timeline steps): the subagent's own tool hooks: in the first run its Bash `PreToolUse` (`sleep`, no `PostToolUse` before the exit); in the revived run two Bash `PreToolUse` and `PostToolUse` pairs and a `PreToolUse` and `PostToolUse` pair next to the root `UserPromptSubmit`, for a tool whose name is outside the S4 capture's closed set (not recorded); and the closing `SessionEnd` (`prompt_input_exit`) after the last step.
- `timeline.jsonl`: one line per observed step, in order: `seq`, `dt_ms` (since launch), `source` (`registry`, `meta`, `hook`, `process`), `op` (`present` for a file already there at launch, `create`, `modify`, `replace` (a new inode), `delete`, `hook`, `signal`, `exit`), `path` relative to this directory, and `doc` (the file as written) or `hook_line` (1-based line of `hooks.jsonl`).
- `hooks.jsonl`: one hook payload per line, in S3's format. Internal-agent `SubagentStop` records (S3's `demo-internal`) are left out; the `permissions/` fixtures show them.
- `sessions/<pid>.json` and `projects/-home-dev-demo/<session id>/subagents/agent-<id>.meta.json`: the files present at the end. A file the timeline deletes is absent; a crash leaves its stale file.
- Ids are fake and continue the S1 to S3 sequences (sessions from `...8000-000000000035`, prompts from `...9000-000000000059`, tool ids from `toolu_test96`, agents from `a000000000000d03e`); pids are synthetic, from 43101; `procStart` uses the observed form (`Tue Jan  6 09:00:00 2026`: UTC, C locale, space-padded day); epoch-ms numbers sit around 2026-01-06T09:00:00Z.
- Reconstruction rule (`demo:` encoding): registry `name` and every `formerNames[]` entry are free text, written `demo:` plus the value, and never stripped; so are `tmux` and `waitingFor` (their values can hold user text) and all hook free text except the recipient below. Meta booleans earlier fixtures alias stay `demo_key_<n>`; `stoppedByUser` and `revivedAt` keep their names. Closed-set values (`status`, `kind`, `entrypoint`, `nameSource`, `pidDomain`, `peerFeatures[]`, `SessionStart` `source`, `SessionEnd` `reason`) are written as recorded, without `demo:`.
- On replay only, strip exactly one leading `demo:` from SendMessage `tool_input.to` in both `PreToolUse` and `PostToolUse`. Keep all other free text unchanged. Resolve the resulting agent id only in the hook’s session (CAP-4).
- Leak tests for dropped registry text (`docs/privacy.md` CLR-2) use the plain tokens `demo-leak-name` (inside `name`) and `demo-leak-former-name` (inside `formerNames`), as substrings, in every serialized output and log.
- The sibling `<pid>.<64 hex>.key` file is deliberately not committed (S4 saw none in its scratch config): [#26](https://github.com/SofianeToumert/swarmalade/issues/26) tests create one in a temp dir to prove it is never opened (RO-6).
- Paths sit under `/home/dev/`.
- Source: S4 O23.
