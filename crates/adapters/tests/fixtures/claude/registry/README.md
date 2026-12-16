# Claude session registry fixtures

Hand-built synthetic stand-ins for spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11)) on Claude Code 2.1.347 (`--bg` sessions report 2.1.348), macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal: how `<claude config dir>/sessions/<pid>.json` is written, changed and removed, in recorded order against the hooks. They hold no captured value. Each scenario directory has `timeline.jsonl`, `hooks.jsonl`, the files present at the end and a README with the scenario, the `demo:` reconstruction rule and the leak tokens.

- `start-exit` (S4 O1, O2, O11): start writes the file with `idle`; `/exit` deletes it before `SessionEnd` `prompt_input_exit`.
- `turn` (O3): `busy` before `UserPromptSubmit`, a name-only write mid-turn, `idle` around `Stop`.
- `tool-running` (O4): a foreground Bash call stays `busy`.
- `bash-mode` (O5): a user `!` command writes `busy`, with no `UserPromptSubmit` or `PreToolUse`.
- `dialog` (O6a, O6b): `waiting` (with `waitingFor`) while a permission dialog is open; Esc writes `idle` before `Interrupt`.
- `background-shell` (O7a): `shell` while a `run_in_background` Bash command runs after `Stop`.
- `background-subagent` (O7b): `busy` while a background subagent runs after `Stop`.
- `subagent-in-process` (O8): a foreground subagent, one process, `busy`.
- `clear` (O10a): `/clear` rewrites the same file with the new id and `sessionSince`; `formerNames` arrives later, with the write that names the new session (seq 14).
- `resume-in-session` (O10b): an in-session `/resume` switches the file to the resumed id.
- `terminal-close` (O13): a closed terminal deletes the file before `SessionEnd` `other`.
- `sigterm` (O14): SIGTERM deletes the file before `SessionEnd` `other`; the 16-key first write.
- `crash` (O15): SIGKILL leaves the stale file, `busy` frozen, and no `SessionEnd`.
- `crash-restart` (O16): `--resume` of the crashed session deletes the stale file, then writes its own.
- `stale-sweep` (O17): startup deletes only the dead-pid file, not a live pid with another `procStart`.
- `print` (O18): print mode writes a file (`entrypoint` `sdk-cli`), never `idle`.
- `bg` (O19): two concurrent `--bg` sessions, each with its own pid, `kind` `bg`; no `tmux` key, `jobId`, and a boolean and `nameSource` that arrive with later writes.
- `resume-running` (O20): a resume of a running session writes a second live file for the same id; when one process exits, its `delete` comes before a `SessionEnd` naming the shared id while the other still runs (seq 22 to 25; fold outcome to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22), `docs/states.md` D42).
- `move-to-background` (O23m): the exit dialog's move to background deletes the file and starts a `bg` fork.

## Lifecycle

Ordering classes follow the S4 timing model: a registry change is known only to within its 50 ms poll interval, a hook to within its run, both on one monotonic clock; `ordered` means the intervals do not overlap, `indeterminate` that they do. Lags are midpoint differences in milliseconds.

| Path | File events | Order against hooks and process | Lag |
|---|---|---|---|
| start (O1, O2) | `create` with `idle`, or a 16-key `create` then a `modify` adding `idle` 150 to 580 ms later | `create` and `SessionStart` `startup`: indeterminate | 35 |
| `/exit` at idle (O11) | `delete`, no status write first | `delete` before `SessionEnd` `prompt_input_exit`: ordered; pid alive at the delete | 56 |
| double Ctrl-D, double Ctrl-C (O12) | `delete` | before `SessionEnd` `prompt_input_exit`: ordered | 158, 230 |
| terminal close, idle and busy (O13) | `delete`, last status unchanged | before `SessionEnd` `other`: ordered | 111, 287 |
| SIGTERM, idle and busy (O14) | `delete` | before `SessionEnd` `other`: ordered | 142, 411 |
| SIGKILL (O15) | none: the file stays, `status` frozen | no `SessionEnd`; pid dead | |
| next start (O15b, O16a, O17) | `delete` of dead-pid files only, with the new `create` | same poll as the `create`: indeterminate | |
| `--resume` of the crashed id (O16b) | `delete` of the stale file, then the new file for the same id | indeterminate (one poll apart) | 53 |
| `/clear` (O10a) | in-place `modify`: new `sessionId`, `sessionSince`, `idle`; `formerNames` comes with the later write that names the new session | `SessionEnd` `clear` before the write, the write before `SessionStart` `clear`: ordered | 104, 160 |
| in-session `/resume` (O10b) | in-place `modify` to the resumed id, `sessionSince` | `SessionEnd` `resume` before `SessionStart` `resume` before the write: ordered | 254, 109 |
| print mode (O18) | 16-key `create`, `busy`, `delete` | last `Stop` and the `delete`: indeterminate; then `SessionEnd` `other` | 52 |
| `--bg` start (O19) | first session: 15-key `create` without `status`, then `busy` (about 1 s poll gap before it); second session: `create` already `idle`, then `busy` | `busy` before `SessionStart` `startup` in both: the hook's registry snapshot already shows `busy` (poll intervals overlap: indeterminate) | |
| `--bg` stop and rm (O19) | `delete` | before `SessionEnd` `other`: ordered | 183 |
| resume of a running session (O20) | a second file for the same `sessionId`: 16-key `create`, then `idle` | the `idle` write and `SessionStart` `resume`: indeterminate | 37 |
| idle 180 s (O9) | none (no heartbeat) | largest poll gap 255 ms | |

## Status

| `status` | Written when | Order | Lag |
|---|---|---|---|
| `idle` | at an interactive start, and at a second `--bg` session's create (O19; the first `--bg` session's file has no `status` until its `busy` write); after `Stop` | after `Stop`: indeterminate in 3 of 3 turns (O3) | 47 |
| `busy` | at prompt submit; through foreground tool calls and subagents (O4, O8); for a user `!` command (O5); while a background subagent runs after `Stop` (O7b); print mode (O18) | before `UserPromptSubmit`: ordered (O3) | 66 |
| `waiting` | while a permission dialog, an AskUserQuestion dialog (O6) or the exit confirmation (O25: written about 3 s after `/exit`) is open; the file then also has `waitingFor`. `dialog` shows the permission case; no fixture shows the exit-confirmation case (O23m, `move-to-background`, recorded no write while its exit dialog was open) | after `PreToolUse`: indeterminate; before `PermissionRequest`: ordered (O6a) | 48, 82 |
| `shell` | while a `run_in_background` Bash command runs after the root's `Stop` (O7a) | after that `Stop`: indeterminate | 43 |

`updatedAt` changes on every write and `statusUpdatedAt` only on a write that sets `status`. Such a write can repeat the value it already has: in `background-subagent` (seq 16 and 17) two `idle` writes 10 ms apart both move `statusUpdatedAt`. A write that sets no `status` (`statusUpdatedAt` unchanged) is a name change (`nameSource`, `nameSince`). Every write is in place (same inode). A `Notification` (`permission_prompt`, `idle_prompt`) writes nothing.

Ids are fake and continue the S1 to S3 sequences; free text uses `demo:` values and paths sit under `/home/dev/`. Ordering classes and lags are reproducible from the S4 records with the spike's `analyze4.py tables`.
