# Claude registry fixture: bg

Hand-built synthetic stand-in for one spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11))
scenario on Claude Code 2.1.347 (`--bg` sessions report 2.1.348, see `bg`), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal. The step order, key layout, JSON types and
closed-set values follow what S4 recorded; every value is synthetic. Ordering classes
(`ordered`, `indeterminate`) are those of the S4 timing model: a 50 ms registry poll, a 100 ms meta
poll, and hook intervals on the same monotonic clock.

- Two concurrent `claude --bg` sessions (local: a background service, a `bg-pty-host` per session and a `bg-spare` claude process, which is the pid the file names). Each root has its own pid and file: `kind` `bg`, `entrypoint` `cli`. The background processes run the newest installed version (2.1.348), not the pinned launcher's.
- A `bg` file has no `tmux` key and carries two keys interactive files lack: `jobId` (the short id `claude agents` shows), after `nameSince` and before `status`, and an unidentified boolean, aliased `demo_key`. The boolean first appears with the file's first `busy` write, last in key order; `nameSource` is absent at create and arrives with a later write, after the boolean.
- The first session's file is created without `status`, `nameSource` or the boolean (15 keys); its next recorded write is already `busy` and adds the boolean (an `idle` write in between, if any, was not observed: the registry poll had a gap of about 1 s there), before its `SessionStart`. A name-only write mid-turn (still `busy`, `statusUpdatedAt` unchanged) adds `nameSource` `auto`. It goes `idle` before the second session's file exists. The second session's file is created already `idle`, with no boolean or `nameSource`; its `busy` write, before its `SessionStart`, adds the boolean, and its `idle` write after `Stop` adds `nameSource` with the new name.
- No `Stop` was recorded for the first session's turn: its file goes `idle` without one. An `idle_prompt` `Notification` comes about 60 s after each session goes `idle` and writes nothing.
- `claude stop` then `claude rm`: the file is deleted, `ordered` before `SessionEnd` (`reason` `other`).
- `claude agents --json` reports these sessions with `status` `idle`, `state` `done`.
- `timeline.jsonl`: one line per observed step, in order: `seq`, `dt_ms` (since launch), `source` (`registry`, `meta`, `hook`, `process`), `op` (`present` for a file already there at launch, `create`, `modify`, `replace` (a new inode), `delete`, `hook`, `signal`, `exit`), `path` relative to this directory, and `doc` (the file as written) or `hook_line` (1-based line of `hooks.jsonl`).
- `hooks.jsonl`: one hook payload per line, in S3's format. Internal-agent `SubagentStop` records (S3's `demo-internal`) are left out; the `permissions/` fixtures show them.
- `sessions/<pid>.json` and `projects/-home-dev-demo/<session id>/subagents/agent-<id>.meta.json`: the files present at the end. A file the timeline deletes is absent; a crash leaves its stale file.
- Ids are fake and continue the S1 to S3 sequences (sessions from `...8000-000000000035`, prompts from `...9000-000000000059`, tool ids from `toolu_test96`, agents from `a000000000000d03e`); pids are synthetic, from 43101; `procStart` uses the observed form (`Tue Jan  6 09:00:00 2026`: UTC, C locale, space-padded day); epoch-ms numbers sit around 2026-01-06T09:00:00Z.
- Reconstruction rule (`demo:` encoding): registry `name` and every `formerNames[]` entry are free text, written `demo:` plus the value, and never stripped; so are `tmux` and `waitingFor` (their values can hold user text) and every hook free-text value, as in the S3 fixtures. Meta booleans earlier fixtures alias stay `demo_key_<n>`; `stoppedByUser` and `revivedAt` keep their names. Closed-set values (`status`, `kind`, `entrypoint`, `nameSource`, `pidDomain`, `peerFeatures[]`, `SessionStart` `source`, `SessionEnd` `reason`) are written as recorded, without `demo:`.
- Leak tests for dropped registry text (`docs/privacy.md` CLR-2) use the plain tokens `demo-leak-name` (inside `name`) and `demo-leak-former-name` (inside `formerNames`), as substrings, in every serialized output and log.
- The sibling `<pid>.<64 hex>.key` file is deliberately not committed (S4 saw none in its scratch config): [#26](https://github.com/SofianeToumert/swarmalade/issues/26) tests create one in a temp dir to prove it is never opened (RO-6).
- Paths sit under `/home/dev/`.
- Source: S4 O19.
