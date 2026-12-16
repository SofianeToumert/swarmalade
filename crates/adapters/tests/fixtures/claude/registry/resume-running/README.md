# Claude registry fixture: resume-running

Hand-built synthetic stand-in for one spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11))
scenario on Claude Code 2.1.347 (`--bg` sessions report 2.1.348, see `bg`), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal. The step order, key layout, JSON types and
closed-set values follow what S4 recorded; every value is synthetic. Ordering classes
(`ordered`, `indeterminate`) are those of the S4 timing model: a 50 ms registry poll, a 100 ms meta
poll, and hook intervals on the same monotonic clock.

- `claude --resume <id>` in a second terminal while the first session still runs: the new process writes its own file naming the same `sessionId` (no copy, no new id), created without `status`, then `idle`, then `SessionStart` (`source` `resume`). Two live files with live pids and their own `procStart` then name one `sessionId`.
- No subagent meta is copied: the finished subagent's meta stays under the one session directory.
- Each process later exits on its own. The second exits first, while the first still runs: seq 22 `delete` of its file, then seq 23 `SessionEnd` (`prompt_input_exit`) naming the shared `sessionId` (the payload does not say which process sent it). The first then exits the same way (seq 24 `delete`, seq 25 `SessionEnd`).
- From seq 22 only one live file names the root, so states.md D42 gives the remaining process `Exact` ownership again. The fold outcome of the seq 23 `SessionEnd` while the first process still runs is to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22) (states.md pending markers, D42). By seq 25 at the latest the root is `Done(Finished)` (PROC-7), before the first process exits, so that exit changes nothing (TR-22).
- Recorded hooks left out of `hooks.jsonl` (with their timeline steps): the subagent's own tool hooks: its Bash `PreToolUse` and `PostToolUse` (`sleep`) and a `PreToolUse` and `PostToolUse` pair next to the notification turn's `UserPromptSubmit`, for a tool whose name is outside the S4 capture's closed set (not recorded).
- `timeline.jsonl`: one line per observed step, in order: `seq`, `dt_ms` (since launch), `source` (`registry`, `meta`, `hook`, `process`), `op` (`present` for a file already there at launch, `create`, `modify`, `replace` (a new inode), `delete`, `hook`, `signal`, `exit`), `path` relative to this directory, and `doc` (the file as written) or `hook_line` (1-based line of `hooks.jsonl`).
- `hooks.jsonl`: one hook payload per line, in S3's format. Internal-agent `SubagentStop` records (S3's `demo-internal`) are left out; the `permissions/` fixtures show them.
- `sessions/<pid>.json` and `projects/-home-dev-demo/<session id>/subagents/agent-<id>.meta.json`: the files present at the end. A file the timeline deletes is absent; a crash leaves its stale file.
- Ids are fake and continue the S1 to S3 sequences (sessions from `...8000-000000000035`, prompts from `...9000-000000000059`, tool ids from `toolu_test96`, agents from `a000000000000d03e`); pids are synthetic, from 43101; `procStart` uses the observed form (`Tue Jan  6 09:00:00 2026`: UTC, C locale, space-padded day); epoch-ms numbers sit around 2026-01-06T09:00:00Z.
- Reconstruction rule (`demo:` encoding): registry `name` and every `formerNames[]` entry are free text, written `demo:` plus the value, and never stripped; so are `tmux` and `waitingFor` (their values can hold user text) and every hook free-text value, as in the S3 fixtures. Meta booleans earlier fixtures alias stay `demo_key_<n>`; `stoppedByUser` and `revivedAt` keep their names. Closed-set values (`status`, `kind`, `entrypoint`, `nameSource`, `pidDomain`, `peerFeatures[]`, `SessionStart` `source`, `SessionEnd` `reason`) are written as recorded, without `demo:`.
- Leak tests for dropped registry text (`docs/privacy.md` CLR-2) use the plain tokens `demo-leak-name` (inside `name`) and `demo-leak-former-name` (inside `formerNames`), as substrings, in every serialized output and log.
- The sibling `<pid>.<64 hex>.key` file is deliberately not committed (S4 saw none in its scratch config): [#26](https://github.com/SofianeToumert/swarmalade/issues/26) tests create one in a temp dir to prove it is never opened (RO-6).
- Paths sit under `/home/dev/`.
- Source: S4 O20.
