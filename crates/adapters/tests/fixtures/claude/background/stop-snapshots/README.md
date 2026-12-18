# Claude background fixture: stop-snapshots

Hand-built from the D48 snapshot definitions, not recorded: one background Bash launch (`b0000a001`), then one `Stop` per case. Only the `Stop` sequence matters; the timeline is a plain hook sequence.

- line 6: (a) complete, the launched shell running: marked running.
- line 8: (c) one running shell whose id is outside CLH-16's pattern (`B0000000Z`): partial, counted, the mark stays running.
- line 10: (d) no `background_tasks` key: no snapshot; counts and marks unchanged.
- line 12: (e) an entry with an unknown status (`demo_unknown_status`): partial, not counted, no mark change.
- line 14: (f) the same id twice: partial (both entries counted), so no finished mark.
- line 16: (g) 33 running shells: partial, the set omitted (over the 32-id cap), counts 33, mark unchanged.
- line 18: (h) a flagged `Stop` (teammate `agent_id`, CLH-1) with an empty array: nothing is derived (no snapshot line), so the mark stays running; read as a complete empty snapshot it would mark the shell finished.
- line 20: (b) complete and empty: marked finished; the root's `SessionEnd` (line 21) keeps it finished.
- The unknown status and the out-of-pattern id are Synthetic counterexamples of the snapshot checks, not observed values.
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
label: Synthetic
bgid: kept
snapshot: 6 complete shell=1 b0000a001
mark: 6 b0000a001 running
snapshot: 8 partial shell=1 -
mark: 8 b0000a001 running
snapshot: 10 none - omitted
mark: 10 b0000a001 running
snapshot: 12 partial - -
mark: 12 b0000a001 running
snapshot: 14 partial shell=2 b0000a001
mark: 14 b0000a001 running
snapshot: 16 partial shell=33 omitted
mark: 16 b0000a001 running
mark: 18 b0000a001 running
snapshot: 20 complete - -
mark: 20 b0000a001 finished
mark: 21 b0000a001 finished
```
