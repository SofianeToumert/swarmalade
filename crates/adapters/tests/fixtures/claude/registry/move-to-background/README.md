# Claude registry fixture: move-to-background

Hand-built synthetic stand-in for one spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11))
scenario on Claude Code 2.1.347 (`--bg` sessions report 2.1.348, see `bg`), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal. The step order, key layout, JSON types and
closed-set values follow what S4 recorded; every value is synthetic. Ordering classes
(`ordered`, `indeterminate`) are those of the S4 timing model: a 50 ms registry poll, a 100 ms meta
poll, and hook intervals on the same monotonic clock.

- `/exit` while a background subagent runs opens a dialog (exit and stop tasks / move to background and exit / stay). S4 recorded no registry write while it was open: the file stayed `busy` until its `delete` (the exit-confirmation `waiting` with `waitingFor` was recorded only in O25, about 3 s after `/exit`, and no fixture shows it). Choosing "move to background": the interactive file is deleted, `SessionEnd` (`prompt_input_exit`), then a new `bg` process writes a file naming a new session id, and `SessionStart` has `source` `fork`: the background copy is a fork.
- The interactive file's name-only write (seq 5, after `UserPromptSubmit`) replaces the derived `name` and sets `nameSource` `auto` and a new `nameSince`, with `status` and `statusUpdatedAt` unchanged.
- The subagent is not carried over: the fork's view reports it did not finish before the previous session ended, and no meta is written under the new session id.
- The fork's file (seq 13) has no `tmux`, `nameSource` or boolean at create, and no `status`. Its `idle` write (seq 14) adds only the status keys; a name-only write (seq 15, `statusUpdatedAt` unchanged, before `SessionStart`: indeterminate) then adds `nameSource` `auto` and the boolean (`demo_key`), in that order, last in key order.
- Recorded hooks left out of `hooks.jsonl` (with their timeline steps): the subagent's Bash `PreToolUse` (`sleep`, no `PostToolUse` before the exit), and the fork's closing `SessionEnd` (`other`) after the last step.
- `timeline.jsonl`: one line per observed step, in order: `seq`, `dt_ms` (since launch), `source` (`registry`, `meta`, `hook`, `process`), `op` (`present` for a file already there at launch, `create`, `modify`, `replace` (a new inode), `delete`, `hook`, `signal`, `exit`), `path` relative to this directory, and `doc` (the file as written) or `hook_line` (1-based line of `hooks.jsonl`).
- `hooks.jsonl`: one hook payload per line, in S3's format. Internal-agent `SubagentStop` records (S3's `demo-internal`) are left out; the `permissions/` fixtures show them.
- `sessions/<pid>.json` and `projects/-home-dev-demo/<session id>/subagents/agent-<id>.meta.json`: the files present at the end. A file the timeline deletes is absent; a crash leaves its stale file.
- Ids are fake and continue the S1 to S3 sequences (sessions from `...8000-000000000035`, prompts from `...9000-000000000059`, tool ids from `toolu_test96`, agents from `a000000000000d03e`); pids are synthetic, from 43101; `procStart` uses the observed form (`Tue Jan  6 09:00:00 2026`: UTC, C locale, space-padded day); epoch-ms numbers sit around 2026-01-06T09:00:00Z.
- Reconstruction rule (`demo:` encoding): registry `name` and every `formerNames[]` entry are free text, written `demo:` plus the value, and never stripped; so are `tmux` and `waitingFor` (their values can hold user text) and every hook free-text value, as in the S3 fixtures. Meta booleans earlier fixtures alias stay `demo_key_<n>`; `stoppedByUser` and `revivedAt` keep their names. Closed-set values (`status`, `kind`, `entrypoint`, `nameSource`, `pidDomain`, `peerFeatures[]`, `SessionStart` `source`, `SessionEnd` `reason`) are written as recorded, without `demo:`.
- Leak tests for dropped registry text (`docs/privacy.md` CLR-2) use the plain tokens `demo-leak-name` (inside `name`) and `demo-leak-former-name` (inside `formerNames`), as substrings, in every serialized output and log.
- The sibling `<pid>.<64 hex>.key` file is deliberately not committed (S4 saw none in its scratch config): [#26](https://github.com/SofianeToumert/swarmalade/issues/26) tests create one in a temp dir to prove it is never opened (RO-6).
- Paths sit under `/home/dev/`.
- Source: S4 O23m.
