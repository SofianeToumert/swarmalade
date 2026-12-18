# Claude wait fixtures (spike S6)

Synthetic stand-ins for spike S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) on Claude Code
2.1.348, macOS 27.2.1. Each scenario directory has its own README (provenance, `demo:` rule, facts). This page holds
the tool inventories and one disposition per explicit-wait candidate (DR-WAIT, states.md D46, privacy.md CLH-11).

## Tool inventory (`system` `init` tools, names only)

C0u: not `--restricted`, `--tools default`, plugins allowed (5 to 6 plugins loaded, so plugin hooks could run).
C0p: `--restricted`, `--tools` naming Bash and every candidate, Haiku 4.5.

| Run | Model | Task tools | Candidates present | Other tools |
|---|---|---|---|---|
| C0u1 | default (`claude-opus-5-5`) | absent | `ListAgents`, `Monitor`, `ScheduleWakeup`, `SendMessage`, `TaskStop`, `Workflow` | `Bash`, `CronCreate`, `CronDelete`, `CronList`, `Edit`, `EnterWorktree`, `ExitWorktree`, `NotebookEdit`, `PushNotification`, `Read`, `RemoteTrigger`, `ReportFindings`, `Skill`, `Task`, `ToolSearch`, `WebSearch`, `Write`, two names outside the vocabulary (lengths 10 and 12) |
| C0u2 | default, `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` | `TaskCreate`, `TaskGet`, `TaskList`, `TaskUpdate` | same | same |
| C0u3 | Haiku 4.5 | `TaskCreate`, `TaskGet`, `TaskList`, `TaskUpdate` | same | same |
| C0p | Haiku 4.5, `--restricted` | (not named) | `ListAgents`, `Monitor`, `ScheduleWakeup`, `SendMessage`, `TaskStop`, `Workflow` | `Bash` |

`TaskOutput` and `WaitForMcpServers` were absent from every list, including C0p, which named both in `--tools`.

## Dispositions (DR-WAIT)

| Candidate | Disposition | Evidence |
|---|---|---|
| `TaskOutput` | unavailable | Absent in C0u and C0p. Tools reference: "Removed in v2.1.277. Previously retrieved output from a background task; Claude reads a background task's output file with `Read` instead" |
| `WaitForMcpServers` | unavailable | Absent in C0u and C0p (tools reference: it "Only appears when tool search is disabled") |
| `ScheduleWakeup` | excluded by documented semantics | Tools reference: "Reschedules the next iteration of a self-paced `/loop`." It names no task or agent |
| `Monitor` | exercised, nonblocking | `monitor` (W3, 3 of 3): the call ended about 0.1 s after it started, before the producer ended |
| `TaskStop` | exercised, nonblocking | `probe-taskstop` (W4): the shell was gone before the `TaskStop` `PostToolUse` (about 0.1 s after Pre), with no end marker. This was cancellation |
| `Workflow` | exercised, nonblocking | `probe-workflow` (W4): `async_launched` about 0.1 s after the start |
| `SendMessage` | exercised, nonblocking | `probe-sendmessage` (W4): `success: false` after about 0.1 s, before `SubagentStop` |
| `ListAgents` | exercised, nonblocking | `probe-listagents` (W4): 12 polls finished before `SubagentStop` and the 13th started after it (about 0.1 to 0.6 s per call) |

No candidate is "exercised, blocking" and none is inconclusive. So on 2.1.348, in the configurations examined,
no documented built-in tool is an explicit wait. Claude waits with a background launch plus a notification turn
(`wait-agent`, `-p` sessions), or with one foreground Bash poll (`wait-shell`), which is a `Working` call.
