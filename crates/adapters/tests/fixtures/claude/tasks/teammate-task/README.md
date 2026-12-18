# Claude tasks fixture: teammate-task

One interactive session with agent teams on (`CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`, `--teammate-mode in-process`): the lead spawns teammate `demo-worker`, which creates and completes task 1 and creates task 2; the lead completes task 2; the teammate creates task 3, sets it `in_progress` and ends its turn.

- A teammate's `TaskCreated`, `TaskCompleted` and `TeammateIdle` carry `agent_id` `a<name>-<16 hex>` (never the subagent shape), `agent_type` equal to its name, `teammate_name` and `team_name` (`session-` and the lead session id's first 8 characters). Its tool calls carry `agent_id` and `agent_type`. The lead's `TaskCompleted` for task 2 carries none of them (privacy.md CLH-1, CLH-8, CLH-9).
- Implicit completion: task 3 was never set to `completed`, yet `TaskCompleted` fired for it twice, each time the teammate ended a turn with it `in_progress` (before its `TeammateIdle`); its file stayed `in_progress` (states.md D47: a duplicate changes nothing).
- The team list is `tasks/session-<8>/`; `teams/session-<8>/` (config and inboxes) is removed at `SessionEnd`, the task list stays (privacy.md CLX-1). Each teammate turn starts with `SubagentStart` and ends with `SubagentStop`, both with the teammate's `agent_id`.
- Recorded hooks left out of `hooks.jsonl` (with their timeline steps): `PostToolBatch` (new on 2.1.348), internal-agent SubagentStop records (empty `agent_type`, no `SubagentStart`; S3's `demo-internal`); none is part of this scenario's answers.
- Source: S6 run `T4-1`.
- `hooks.jsonl`: one hook payload per line, in append order. `timeline.jsonl`: one step per observation, in order:
  `seq`, `dt_ms` (since the first hook or launch), `source` (`hook`, `fs`, `registry`, `marker`, `process`, `tty`), `op`
  and either `hook_line` (1-based line of `hooks.jsonl`) or `path` (and `doc` for a task file). Hook steps carry
  `dt_end_ms` (the hook's end): the event came before `dt_ms`. Observation steps (`fs`, `registry`, `marker`,
  `process`) carry `dt_lo_ms` (the previous poll), so `[dt_lo_ms, dt_ms]` is the observation interval (S4 timing
  model: overlapping intervals are `indeterminate`). `process` `sample` steps are the first liveness sample after a
  Bash `PostToolUse`, with the marked commands alive at it; `alive` and `gone` are the first and last sightings of
  a marked command (`mk:<n>`). `storage/` holds the task files present at the end. `.output` files appear by name
  only; their bytes (tool output) were never read (privacy.md NEVER-4).
- Hook config (INST-8 form): every event, `matcher` `*` for tool events, command
  `{ demo:capture; } >/dev/null 2>&1; exit 0`, timeout 10, sync.
- Reconstruction rule (`demo:` encoding): every free-text value (`prompt`, `last_assistant_message`,
  `transcript_path`, `task_subject`, `task_description`, every `tool_input` and `tool_response` string, every
  `background_tasks` `command` and `description`) is `demo:` text; closed-set values (`hook_event_name`,
  `tool_name`, `permission_mode`, `source`, `SessionEnd` `reason`, `agent_type`, `status`, `type`) and decimal
  task ids are written as recorded; a closed value outside the capture's vocabulary, recorded by length only, is
  written `demo-unlisted-<length>`. `effort` and `context_window` hold `demo_key`, as in the S5 fixtures. A
  free-text value holds a leak token when the capture saw that token there: `demo-leak-subject` (task subjects),
  `demo-leak-command` (`command`), `demo-leak-desc` (`description`), `demo-leak-bgtask` (every `background_tasks`
  entry text, added here), `demo-worker` (teammate name). Marked commands are written
  `touch /home/dev/tmp/mk/demo-<n>.start; sleep <N>; touch /home/dev/tmp/mk/demo-<n>.end`.
- Ids are fake and continue the S1 to S5 sequences (sessions from `...8000-00000000005d`, prompts from
  `...9000-000000000086`, tool ids from `toolu_test136`, agents from `a000000000000d04a`, teammates
  `ademo-worker-...e0002`, pids from 43193); background shell ids are synthetic in the observed shape (`b0000000a`
  on). One recorded id maps to one fake id across hooks, the timeline and storage. Paths sit under `/home/dev/`.
- Provenance: spike S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)), Claude Code 2.1.348,
  macOS 27.2.1; headless runs `-p` with Haiku 4.5, interactive runs in tmux with the default model and
  `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`. The timing and order of steps, key layout, JSON types and closed-set values
  follow what S6 recorded; every value is synthetic.

Facts (read by `crates/adapters/tests/tasks.rs` and `background.rs`):

```facts
label: Observed
implicit_completion: 3
```
