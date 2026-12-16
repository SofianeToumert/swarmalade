# Claude subagent meta fixtures

Hand-built synthetic stand-ins for spike S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11)) on Claude Code 2.1.347, macOS 27.2.1, interactive in tmux 3.6a inside the herdr terminal: how `<claude config dir>/projects/<project>/<session id>/subagents/agent-<id>.meta.json` changes when a finished subagent runs again, in recorded order against the hooks. They hold no captured value. Each scenario directory has `timeline.jsonl`, `hooks.jsonl`, the meta files present at the end and a README with the scenario, the `demo:` reconstruction rule and the leak tokens.

- `revive-sendmessage-bg` (S4 O21): SendMessage re-runs a finished background subagent; `finished` is dropped, then set again; no `revivedAt`.
- `revive-sendmessage-fg` (O22): the same for a foreground subagent; the SendMessage call blocks during the run.
- `revive-resume` (O23): exit with a background subagent running, `--resume`: no revival; a SendMessage then revives it, without `revivedAt`.
- `revive-agent-view` (O25c): a message typed in a finished subagent's own view writes `revivedAt`.
- `stop-and-revive` (O25, O25b): the user stops a running subagent (`stoppedByUser: true`, kept as a closed boolean end signal: `docs/privacy.md` CLM-1, PD38; `docs/states.md` D44); SendMessage is refused; a typed message revives it with `revivedAt` (D43).
- `fork-no-copy` (O24a, O24b, O24c): `--fork-session` copies no meta file; SendMessage from the fork fails.

## `revivedAt`

| Path | `revivedAt` | `finished` during the revived run | Order | Lag |
|---|---|---|---|---|
| SendMessage, background subagent (O21) | never written | absent (rewrite, new inode) | rewrite and second `SubagentStart`: indeterminate | 42 |
| SendMessage, foreground subagent (O22) | never written | absent | rewrite and second `SubagentStart`: indeterminate | 70 |
| `--resume` of a session whose subagent was stopped by the exit (O23) | never written | stays absent; no revival | | |
| SendMessage after that resume (O23) | never written | absent, then `true` at `SubagentStop` | | |
| typed message in the subagent's view, finished subagent (O25c) | written (epoch ms), kept by every later rewrite | absent, then `true` at `SubagentStop` | rewrite before or with the second `SubagentStart`: indeterminate; `SubagentStop` and the `finished` rewrite: indeterminate | 34, -4 |
| stop from the subagent's view (O25) | not written; the rewrite sets `stoppedByUser: true`, an end signal like `finished` (D44) | absent; no `SubagentStop` | | |
| typed message in the subagent's view, user-stopped subagent (O25) | written, with `stoppedByUser: false`, which the next rewrite removes | absent, then `true` | rewrite before the second `SubagentStart`: ordered | 142 |
| SendMessage to a user-stopped subagent (O25b) | none: refused, no `SubagentStart` | unchanged | | |
| `--fork-session` (O24a, O24b, O24c), move to background (O23m), resume of a running session (O20) | no copy of the meta file is made | | | |

Every meta change rewrites the whole file (a new inode). Ordering classes follow the S4 timing model (a 100 ms meta poll, hooks on the same monotonic clock); lags are midpoint differences in milliseconds, reproducible from the S4 records with the spike's `analyze4.py tables`.

Ids are fake and continue the S1 to S3 sequences; free text uses `demo:` values and paths sit under `/home/dev/`.
