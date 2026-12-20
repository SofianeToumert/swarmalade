# States and merge rules

This page is the contract for the pure fold in `crates/core` (`core::fold`):
which state each node is in, and how events from several sources merge into
one model. It was written for [#6](https://github.com/SofianeToumert/swarmalade/issues/6) (M0, epic [#1](https://github.com/SofianeToumert/swarmalade/issues/1)).

Fold tests will enforce it rule by rule. Changing a rule means changing this
page and its test in the same change. Privacy rules (what the log keeps) live
in `docs/privacy.md` ([#7](https://github.com/SofianeToumert/swarmalade/issues/7)), not here.

## How to read this page

Every rule is a table row whose first cell is its ID.

- IDs are `PREFIX-n`: `ORD` ordering, `LATE` late and async arrival, `SRC`
  source priority and availability, `DER` state derivation, `TR` transitions,
  `WU` waiting_user, `WA` waiting_agent, `REL` relationships used by state
  rules, `PROC` process, done and revival, `RET` retention, `JOIN` identity
  joins.
- IDs are stable: never renumbered or reused. A removed rule stays in its
  table with the text "Retired" and the reason. New rules take the next free
  number.
- One fold test per rule (or per transition row). A test carries the ID in its
  name, lower-case with underscores:
  `fn wu_11_unrelated_tool_end_keeps_request`.
- "Planned enforcement" names the issue whose fold tests are meant to assert
  the rule. No such test exists yet.
- `Dn` points to a decision taken where the design in epic
  [#1](https://github.com/SofianeToumert/swarmalade/issues/1) is silent; see
  [Decisions](#decisions).
- Status, per rule:
  - blank: settled;
  - **pending Sx (#N)**: the semantic rule stands, but the named provider
    signal or value waits on that spike. Its fold test may land after the
    spike, and the spike's resolution updates the rule in the same change;
  - **to confirm in #N**: a provider name no spike covers; the named
    implementation issue confirms or corrects it.
- Time: event time (the envelope `ts`) measures windows between events
  (tombstones) and sets every deadline. `core` never reads the wall clock; the
  caller supplies **`now`**. A deadline passes at a fold step, not at `now`
  (see **deadline** below and ORD-8), and a time-driven change takes its
  deadline instant as its timestamp (DER-2). So a replay and a live fold that
  reach the same `now` give the same model (ORD-4, ORD-7).

Terms:

- **node**: `NodeKey {agent, scope, id}`.
- **call**: an active tool call, keyed by `CallId` (the provider tool-use id
  when present, else synthetic). It carries the turn it opened in.
- **request**: an outstanding permission or input request. It carries the
  turn it was raised in, or no turn tag (LATE-5, WU-6).
- **turn**: one prompt-to-stop cycle of a node. The node's **current turn** is
  the latest one started; it is **open** until it ends. An **earlier turn** is
  a turn started before the current one (LATE-4).
- **a new turn starting**: `TurnStarted` of a turn that is neither current
  nor earlier (an untagged `TurnStarted` included, LATE-5), or LATE-4's
  implicit start of an unseen turn by an event that opens something. Both count as `TurnStarted` of a new turn for WU-9 (D34), WU-6
  and PROC-5 (revival).
- **ending a turn**: `TurnEnded` of the current turn, LATE-5's implicit end
  when a new turn starts, or PROC-8's `ResultReturned` for the node: a
  turn-tagged one (Codex V2) only when its turn is current, an earlier turn's
  acting under LATE-4 alone (D52); an untagged one (Codex V1, to confirm in
  [#54](https://github.com/SofianeToumert/swarmalade/issues/54)) as LATE-5's
  untagged `TurnEnded`. Its effects are DER-3 (calls) and WU-9 (requests).
- **push event**: a hook record about the node. A Claude `permission_prompt`
  Notification is not one (WU-14). A Claude `TaskCreated` or `TaskCompleted`
  record is not a push event of any node (D47).
- **`last_event_at`**: the `ts` of the latest record applied to the node, of
  any kind. Display only: no rule reads it. Claude task records (D47) never
  update it.
- **direct child**: a child through the node's winning relationship (REL-1).
- **working child**: a child whose state is `Working`, `WaitingUser` or
  `WaitingAgent`. WA-4, WA-5, WA-6, TR-7, TR-8 and TR-9 all use this set.
- **linked**: a delegation call is linked to a child while REL-7's
  correlation to that call incarnation holds and the corresponding parent
  edge survives disagreement and cycle checks (REL-6, REL-7).
- **qualifying child**: a direct child whose spawn mode is non-background, or
  unknown while the parent has no unlinked background delegation started in
  the current turn (WA-5, D29). A linked Claude child's spawn mode is never
  unknown: it follows its call's effective background flag (REL-6, REL-7,
  D39).
- **flag-unknown spawn mode**: Retired (S2, [#9](https://github.com/SofianeToumert/swarmalade/issues/9)). A Claude delegation's
  background flag is never unknown: an absent `run_in_background` starts as
  foreground and the first valid unflagged end record decides from then on
  (REL-7, D39).
- **effective background flag**: the background flag of a Claude delegation
  call incarnation at a fold step: its start flag until its first valid
  unflagged end record, and what that end record shows from then on (REL-7,
  D39). Flagged records (JOIN-4) never feed it. Every rule that reads a
  Claude call's `background` reads this flag.
- **live**: any state but `Done`. `Disconnected` is live.
- **activity observation**: a non-push observation that maps to live
  activity in the SRC-6 table.
- **state-bearing event**: a push event (WU-14's Notification and D47's task
  records excluded) or an activity observation (SRC-6). D48's display fields
  do not change whether their enclosing `ToolEnded` or `TurnEnded` is
  state-bearing: those events stay state-bearing. `ProcessExited` also counts, but only where
  a PROC rule names it (PROC-1, PROC-2, and the exit `ts` in PROC-4).
  Discovery-only rows (RET-5), `RelationshipObserved` / `RelationshipClosed`
  and metadata-only rows (the "Lifecycle and metadata" column of SRC-6) are
  not state-bearing: a Codex `threads` poll, for example, never reconnects a
  `Disconnected` node (PROC-6). DER-1 row 8 reads whether the node has had
  one since it was created or revived. D35.
- **deciding source**: the source whose facts decide the node's activity
  (SRC-2).
- **deadline**: an instant computed from event times. At a fold step, a
  deadline has passed when that step's instant is after it. The step's
  instant is the record's `ts` while folding records, and `now` only after
  the last record. Deadline effects apply at their place in ORD-1 order
  (ORD-8).

## States

| State | Fields | Meaning |
|---|---|---|
| `Unknown` | | Node known (discovery, process scan, relationship) but no state-bearing event (Terms) since it was created or revived |
| `Working` | | Its deciding source says it is working (DER-1 row 7) |
| `WaitingUser` | `uncertain: bool` | At least one outstanding request; `uncertain` per WU-15 |
| `WaitingAgent` | `on: Option<NodeKey>`, `inferred: bool` | `inferred: false`: explicit wait or blocking foreground delegation (WA-1, WA-2), the only cases [#6](https://github.com/SofianeToumert/swarmalade/issues/6) allows; `inferred: true`: WA-5, from [#22](https://github.com/SofianeToumert/swarmalade/issues/22) (D15) |
| `Idle` | `bg_children: u32` | Not working, not waiting; `bg_children` counts working direct children (WA-4) |
| `Done` | `Exited` / `Finished` / `Stale` | Ended: process exit with exact ownership, finished by the provider, or aged out of `Disconnected` |
| `Disconnected` | | Its host process exited but the node was only assumed to belong to it |

"Needs you below" is a derived flag on a node, not a state: one of its
descendants waits on the user (WA-7).

## Semantic events

| Event | Provider triggers (informative) | Status |
|---|---|---|
| `SessionStarted` | Claude `SessionStart`; `SubagentStart` (subagent node, id `agent_id`, scoped by the root `session_id`) | |
| `SessionEnded` | Claude `SessionEnd`, `SubagentStop` | Codex `SubagentStop` marks a child turn boundary and does not imply `SessionEnded` (D50). |
| `TurnStarted{turn}` | Claude `UserPromptSubmit`; Codex `task_started` / `turn_started`; OpenCode `task` resume of a known `task_id` | Claude turn ids (candidate `prompt_id`, privacy.md CLH-2): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25); OpenCode: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) |
| `TurnEnded{turn, how, bg_counts?, bg_shells?, partial?}` | Claude `Stop` (Completed; the `bg_` fields are D48's display-only snapshot, privacy.md CLH-16 (b)), `Interrupt` (Aborted, D40); Codex `task_complete` / `turn_complete` (Completed), `turn_aborted` (Aborted) | Claude `Interrupt` (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10), Claude Code 2.1.347): it fired, and `Stop` did not, when the user pressed Esc or picked No at a permission dialog, pressed Ctrl-C twice there, pressed Esc at an AskUserQuestion dialog (all `reason: permission_denied`), or pressed Esc while an approved command ran (`reason: stop`). Its turn id is kept per privacy.md CLH-2 (S3 saw `prompt_id` on 11 of 11; until [#25](https://github.com/SofianeToumert/swarmalade/issues/25) confirms `prompt_id` as the turn id it is dropped and the `Interrupt` is untagged, LATE-5). Observed for root dialogs only: it carried no `agent_id` in 11 of 11 and names the root; denial at a subagent's dialog (whether `Interrupt` fires and which node it names): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) (not run in S3). Three cases fire no `Interrupt`: deny with feedback (No, then Tab and text), which ends with `Stop`; one Ctrl-C at a dialog, which fires no hook and leaves the dialog open; and closing the terminal, which fires only `SessionEnd` (`reason: other`) |
| `ToolStarted{call, name, delegating, background?}` | Claude `PreToolUse`; OpenCode `tool.execute.before` | Claude `background?`: the record's explicit `run_in_background` on `Agent` and its `Task` alias only (D39), absent when the payload has none (never `false`, privacy.md CLH-4). Bash's `run_in_background` is dropped (privacy.md CLH-4) and is never delegation evidence; a Bash launch shows only through D48. It is evidence only: REL-7 derives the start flag and the effective background flag from the incarnation's unflagged records (D39), and rules read the effective flag. OpenCode: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) |
| `ToolEnded{call, launched?, bg_task?}` / `ToolFailed{call, reason}` | Claude `PostToolUse` / `PostToolUseFailure`, `PermissionDenied` (`ToolFailed{C, permission_denied}`, D40); OpenCode `tool.execute.after` | Claude `launched` (privacy.md CLH-13): present only on a delegation's end whose allowlisted status says launched (`true`) or completed (`false`). On an unflagged record it is end evidence: the first valid one sets the effective background flag from that record on (REL-7, D39). A flagged record's `launched` is never flag evidence (JOIN-4). `ToolFailed` never carries it. Claude `bg_task` (privacy.md CLH-16 (a)): the provider background task id of a Bash call that went to the background (at launch, by timeout or by `Ctrl+B`); display-only (D48). S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)): a background Bash `PostToolUse` comes at launch, so the call ends there (D46). Claude `PostToolUseFailure` (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10)): seen only for a command that exited non-zero, with `is_interrupt: false`; denials and an interrupted running command fire none. Claude `PermissionDenied`: the mapping is docs-sourced (help text of 2.1.346 and 2.1.347; it was not elicited, privacy.md CLH-15) |
| `PermissionAsked{tool?, call?}` | Claude and Codex `PermissionRequest` (no call id); OpenCode `permission.asked` | Claude (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10)): no `tool_use_id` in 26 of 26 requests; each came 83 to 93 ms after its `PreToolUse`, with exactly one active call of the same tool name, so WU-2 gives `Correlated`. Parallel calls were serialized: the second call's `PreToolUse` and request came only after the first call's `PostToolUse`. A subagent's request carries its `agent_id` and joins the subagent's node (privacy.md CLH-1). AskUserQuestion asks through `PermissionRequest` with `tool_name` `AskUserQuestion` (WU-5). S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12), D45): with sync hooks, Codex's request hook started 39 to 40 ms after the `PreToolUse` hook ended (3 of 3, codex-cli 0.178.0), and its payload has no `tool_use_id`; with an async `PreToolUse` (not installed, D45) the request stamped 6.9 to 10.2 ms after the `PreToolUse` on Claude (3 of 3) and once 0.006 ms before it on Codex (1 run, 0.177.4). OpenCode call id: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) |
| `PermissionResolved{call?, outcome}` | Claude `Interrupt` with `reason: permission_denied` (`Denied`, no call, WU-7, D40); Claude `PermissionDenied` (`Denied`, call from `tool_use_id`, D40) | Claude (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10), Claude Code 2.1.347): approving fires no hook, so `ToolEnded(C)` resolves the request (WU-8). Esc or No at the dialog, two Ctrl-C, and Esc at an AskUserQuestion dialog fire only `Interrupt` `permission_denied`. Deny with feedback, print-mode auto-deny (`--permission-prompts none`) and one Ctrl-C fire no resolution signal: WU-9 cancels the request when the turn ends. Closing the terminal fires only `SessionEnd` (WU-10). `PermissionDenied`: docs-sourced (help text of 2.1.346 and 2.1.347); auto mode allowed the authored command, so it was not elicited. Observed `PermissionDenied` payload and fixture: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25). A subagent's `PermissionDenied` carries its `agent_id` (docs), which privacy.md CLH-1 flags, so it changes no call or request (JOIN-4, D40). Denial at a subagent's dialog (whether `Interrupt` fires and which node it names): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) (not run in S3) |
| `NeedsInput` / `InputResolved` | Claude MCP elicitation Notification (`elicitation_dialog`, docs only); OpenCode `question.asked` | Claude (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10)): AskUserQuestion raises `PermissionAsked`, not `NeedsInput` (WU-5). MCP elicitation: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25): it needs an MCP server and cannot be triggered under `--strict-mcp-config` without a stub server. OpenCode: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) |
| `RelationshipObserved` / `RelationshipClosed` | Claude meta `toolUseId` and `parentAgentId` (claims, REL-7); Codex child `session_meta.source.subagent.thread_spawn.parent_thread_id` (`Exact`, D50), the `thread_spawn_edges` row `open` (observed) and `closed` (closed); OpenCode `parent_id` | Codex (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), codex-cli 0.178.0, D50): the child's `session_meta`, `threads.source` and its edge row name the same spawner in 78 of 78 children (V1 and V2, levels 1 and 2); no kept hook field does (REL-2: `SubagentStop.transcript_path` names the spawner's rollout, but it is a dropped path and arrives at the end of a child turn, D50). An edge is inserted `open` during the spawn call and reaches `closed` only through V1 `close_agent` (PROC-7). Reading them is [#53](https://github.com/SofianeToumert/swarmalade/issues/53) (db) and [#54](https://github.com/SofianeToumert/swarmalade/issues/54) (rollouts) |
| `ResultReturned{child, parent, turn?}` | Codex V2 `item_completed` `SubAgentActivity` with `kind: completed` (item id `subagent-completed-<child turn>`) in the recipient's rollout (D52); OpenCode parent's `task` call returning | Codex V2 (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), D52): persisted once per completed child turn, `parent` is the initiator of that turn (the thread whose turn started it, which can differ from the tree parent: 3 of 3 in R4) and `turn` is the completed turn. The result text reaches the tree parent separately (`agent_message`, no turn id), which is not this event. Codex V1 (no turn id: a `<subagent_notification>` user message to the parent): to confirm in [#54](https://github.com/SofianeToumert/swarmalade/issues/54). OpenCode: S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) |
| `MessageSent{call, from, to?}` | Claude `PostToolUse` of SendMessage carrying `send_outcome: delivered` (privacy.md CLH-13), once per root session, `tool_use_id` and call incarnation (REL-7, LATE-2) ([#81](https://github.com/SofianeToumert/swarmalade/issues/81)); never from `PreToolUse`, `PostToolUseFailure` or `send_outcome: error` | `from` is the record's valid `agent_id`, or the root for an unflagged record with no `agent_id` key (privacy.md CLH-1, REL-7, JOIN-1); a flagged sender (JOIN-4) emits none. `to` is the recipient only when both capture and the reader kept it (privacy.md CAP-4, CAP-7); a dropped recipient gives no `to` and no arc. S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) |
| `TaskCreated`, `TaskCompleted` | Claude `TaskCreated`, `TaskCompleted` | Display-only task facts (D47); never push events, never state-bearing. S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348): `TaskCreate` fires `TaskCreated` inside the call, after the task file is created and before the `PostToolUse`; `TaskUpdate` to `completed` fires `TaskCompleted` before the file is rewritten and before the `PostToolUse`; a teammate ending its turn with an `in_progress` task fires `TaskCompleted` with no update (JOIN-4). `in_progress`, `pending` (reopen) and `deleted` fire nothing, nor does completing a task already `completed`. Availability depends on mode and model: S6's tool inventories found the task tools on the default model only with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`, and by default on Haiku 4.5; `claude --bg` sessions have them on every model (tools reference; S6 J1). |
| `Observed{state}` | Pull, screen and process observations | Mapping in SRC-6 |
| `ProcessExited{pid, proc_start}` | Process scan | |

Provider triggers are informative: adapters own the mapping
(`docs/adding-an-adapter.md`). A Claude `permission_prompt` Notification
raises nothing (WU-14). A Claude record flagged `agent_id_invalid` never joins
an agent node. Its delegation evidence can still affect derived state (JOIN-4).

## Ordering

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| ORD-1 | The fold applies records in ascending `(ts, kind_rank, src_rank, segment, offset)`, where `segment` and `offset` are the log file and line position. `kind_rank` comes right after `ts`, so precedence applies across sources (D13, user decision). | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-2 | `kind_rank` at equal `ts` is the explicit tie-precedence list below this table, lowest rank first (D1). ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 2) | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-3 | `src_rank`: hook < pull < screen < proc. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-4 | Determinism: the same log and the same `now` give an equal model. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-5 | Delivery order does not matter: feeding the fold the same keyed records in any order (they are sorted by ORD-1 first) gives an equal model. This is a property test over permutations of the input before the canonical sort. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-6 | Independent nodes commute. Two nodes are independent when no relationship, shared ownership record or join key links them. Interleaving their events in any way that keeps each node's own order gives an equal model (property test). Dependent nodes are ordered by ORD-1 only; cross-node rules (WA-4, WA-5, WA-7, PROC-7) read other nodes through derived predicates that DER-1 recomputes after every step, so their result is defined by the canonical order. No order-insensitivity is promised within one node. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-7 | Incremental equivalence: when the live tailer appends a record whose ORD-1 key sorts before records already folded, the resulting model equals a full refold of the log in canonical order. How (rewind to a checkpoint and replay, for example) is the fold's choice. D24. | Cost: pending S12 ([#35](https://github.com/SofianeToumert/swarmalade/issues/35)) | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| ORD-8 | Deadlines are fold steps. A time-driven change (SRC-2 push deadline, WU-13, PROC-4, RET-2, RET-3, D47's task-fact deadline) applies at its deadline instant, after every record with `ts` at or before that instant and before every record with a later `ts`. After the last record, the deadlines strictly before `now` apply in instant order; a deadline equal to `now` has not passed yet (Terms, deadline). Replay therefore equals live folding (ORD-4, ORD-7). D30. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |

ORD-2 ranks, lowest first:

1. `SessionStarted`
2. `TurnStarted`
3. `ToolStarted`
4. `PermissionAsked`, `NeedsInput`
5. `PermissionResolved`, `InputResolved`
6. `RelationshipObserved`, `RelationshipClosed`, `ResultReturned`,
   `MessageSent`, `TaskCreated`, `TaskCompleted`, `Observed`
7. `ToolEnded`, `ToolFailed`
8. `TurnEnded`
9. `SessionEnded`
10. `ProcessExited`

Ranks 1, 2, 3, 4 (`PermissionAsked`), 5 (`PermissionResolved`), 7, 8 and 9
are the fixed tie precedence that [#20](https://github.com/SofianeToumert/swarmalade/issues/20) calls for. `NeedsInput` and `InputResolved` share
the ranks of their permission analogues; rank 6 keeps other in-session
activity inside an open turn; `ProcessExited` sorts last because an exit
follows everything the process hosted (D1).

## Late and async arrival

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| LATE-1 | `ToolEnded(C)` or `ToolFailed(C)` for a call `C` that is not active leaves a tombstone for `C` on that node at the end event's `ts`. A `ToolStarted(C)` applied later, with `ts` at most 10 min after the tombstone, is ignored. S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)): 0 capture-ts inversions in n = 377 sync and n = 266 async Pre/Post pairs (Claude Code 2.1.348, codex-cli 0.177.4 and 0.178.0): no end stamped before its own call's start; window unchanged (D45). This is a sample, not a bound. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| LATE-2 | A `ToolStarted(C)` more than 10 min after the tombstone opens a new call. For Claude this starts a fresh incarnation for REL-7, including the start record itself. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| LATE-3 | `PermissionResolved(C)` applied before any request on `C` leaves a tombstone the same way; a request later correlated to `C` within 10 min is dropped. A `PermissionResolved` without a call id (Claude `Interrupt`, WU-7) leaves no tombstone: it resolves at most one request already outstanding at its ORD-1 position, and a later request is never dropped because of it. S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)). | Claude `PermissionDenied` (call-bearing): docs-sourced; observed payload and fixture: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| LATE-4 | Turn guard: once the node's current turn is `t2`, an event tagged with an earlier turn `t1` (one started before `t2`) may close what belongs to `t1` (end `t1`'s calls, resolve `t1`'s requests) but never opens anything: it adds no call, raises no request, and does not make `t1` current again. It never touches `t2`'s calls or requests. An event tagged with a turn `t3` the node has not seen is not an earlier-turn event. If it opens something (`TurnStarted`, `ToolStarted`, `PermissionAsked`, `NeedsInput`), it first starts `t3`: LATE-5's implicit end applies to the current turn, `t3` becomes current, then the event applies. This implicit start is a new turn starting (Terms) for WU-6, WU-9 and PROC-5. If it only closes (`ToolEnded`, `ToolFailed`, `PermissionResolved`, `InputResolved`, `TurnEnded`), it acts only on what it names by call id (LATE-1, LATE-3) and starts no turn. D33. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| LATE-5 | Turn scoping (D25). `TurnEnded(t)` ends turn `t` only if `t` is current; for an earlier `t` it acts under LATE-4 alone. `TurnStarted(t2)` while `t1` is current ends `t1` first, with the effects of `TurnEnded(t1)` (ending a turn: DER-3, WU-9). `TurnStarted(t)` for the current turn changes nothing. Untagged events (no turn id) belong to the current turn at their ORD-1 position: an untagged `TurnEnded` ends the current turn if one is open and otherwise changes nothing; an untagged `TurnStarted` starts a new anonymous turn; untagged calls and requests are tagged with the current turn when it is open, and carry no turn tag otherwise. | Claude turn ids: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |
| LATE-6 | Tombstone windows use event time, never arrival order or `now`. | | [#20](https://github.com/SofianeToumert/swarmalade/issues/20) |

## Source priority and availability

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| SRC-1 | Source priority for a node's activity: push (hook) > pull > screen > proc. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| SRC-2 | Deciding source, chosen before any activity predicate (D26). Push decides until the push deadline (last push event `ts` + 30 min) has passed at the fold step (ORD-8). After the deadline, the highest-priority other source with an activity observation of the node decides. When the node has no push event at all, the highest-priority source with an activity observation decides. If there is none, push keeps deciding with its existing facts (nothing expires by time alone, matching WU-12 and RET-1). | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| SRC-3 | Stale push facts (D26): when another source first decides after the push deadline, whenever that happens (at the deadline itself if it already has an activity observation of the node, or later at its first activity observation), the node's open turn, its active calls that are not `background`, and its waits are suspended from that step on. Suspended facts never count for DER-1, even after push decides again; they can still be closed (a late `ToolEnded` closes its call without a tombstone). A new push event makes push decide again from new facts. A Claude call is `background` here when its effective background flag (REL-7, D39) is `true`. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| SRC-4 | Scope: SRC-1 to SRC-3 arbitrate only activity (`Working`, `WaitingAgent`, `Idle`). Requests (WU), process exit (PROC-1, PROC-2) and end signals (PROC-7) apply whatever their source. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| SRC-5 | A source reporting `Unavailable` (for example a busy or missing SQLite database) contributes no observations and changes no node's state or lifecycle. SQLite errors map to `Unavailable` per D55 (S8, [#15](https://github.com/SofianeToumert/swarmalade/issues/15)). D2, D55. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| SRC-6 | Observations map to live activity and to lifecycle and metadata per the table below. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |

SRC-6 observation mapping:

| Source | Live activity | Lifecycle and metadata |
|---|---|---|
| Claude registry ([#26](https://github.com/SofianeToumert/swarmalade/issues/26)) | `busy` → working, `idle` → idle, `shell` → working (D41); any other value (`waiting` included) or none gives no observation; observations come only from a live file (D42) | process ownership (PROC-9, D42) |
| Claude subagent meta ([#26](https://github.com/SofianeToumert/swarmalade/issues/26)) | none | `finished` and `stoppedByUser: true` → PROC-7 (D44), `revivedAt` → PROC-5 (D43) |
| Codex `threads` ([#53](https://github.com/SofianeToumert/swarmalade/issues/53)) | none | discovery-only (RET-5), `archived` → PROC-7, edges `open` / `closed` → relationship facts only (RET-5, PROC-7; S7 [#14](https://github.com/SofianeToumert/swarmalade/issues/14): an edge row is first visible `open` before the child's `SubagentStart` and first hook in 78 of 78 children, its insert during or after the spawn call's `PreToolUse` (overlapping it in 72, after it in 6) and before or during its `PostToolUse` (before it in 65, overlapping it in 13), S7 capture totals of which the committed fixtures hold 32 edges (29 overlapping the `PreToolUse` and 3 after it; 28 before the `PostToolUse` and 4 overlapping it); it is never deleted), cwd, branch, role, nickname, source |
| OpenCode `session` table ([#57](https://github.com/SofianeToumert/swarmalade/issues/57)) | none | discovery-only (RET-5), `parent_id` relationships |
| herdr screen ([#61](https://github.com/SofianeToumert/swarmalade/issues/61)) | herdr status values per [#61](https://github.com/SofianeToumert/swarmalade/issues/61), `blocked` included (it reads as working for DER-1 row 7); `blocked` also adds a screen request (WU-6), not-blocked removes it and starts the WU-13 timer | join keys only (JOIN-1) |
| Process scan ([#62](https://github.com/SofianeToumert/swarmalade/issues/62)) | none | ownership, `ProcessExited` |

SQLite access is adapter behaviour, not a fold rule: D55 and privacy.md RO-7
(S8, [#15](https://github.com/SofianeToumert/swarmalade/issues/15)); implemented in [#53](https://github.com/SofianeToumert/swarmalade/issues/53) and [#57](https://github.com/SofianeToumert/swarmalade/issues/57).

## State derivation

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| DER-1 | After every applied record (and at each deadline), the node's state is recomputed from its facts by the first matching row of the list below this table. DER-1 is authoritative: the transitions table only lists its consequences. Ranking `WaitingUser` above `WaitingAgent` above `Working` is D3. A Claude call's `background` is its effective background flag (REL-7, D39). | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21), [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| DER-2 | `state_since` is the timestamp of the change: the `ts` of the record that caused it, or, for a time-driven change, its deadline instant (PROC-4 stale, SRC-2 push expiry, WU-13 uncertainty). It resets only when the state variant changes, not when fields change (`Idle{1}` → `Idle{2}`, or `uncertain` flipping). D4, D18. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21), [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| DER-3 | Ending a turn (Terms) ends that turn's active calls that are not `background` (for Claude, whose effective background flag is `false`, REL-7, D39). Background calls persist. D5. A Claude background Bash call ends at launch (S6, [#13](https://github.com/SofianeToumert/swarmalade/issues/13): see D46 for the DR-BG evidence and the indeterminate J1 launch), so a turn end finds none of it active; the shell is not a call (D46). | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21), [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| DER-4 | Entering `Done` clears the node's activity facts: open turn, active calls, waits, outstanding requests (as Cancelled) and screen requests. Relationships, labels, counters and tombstones stay. A revived node starts with empty activity facts. D19. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |

DER-1 rows, first match wins:

1. ended → `Done{how}`
2. disconnected → `Disconnected`
3. at least one outstanding request → `WaitingUser`
4. pick the deciding source (SRC-2); rows 5 to 7 use only its facts
5. push decides and WA-1 or WA-2 holds → `WaitingAgent{inferred: false}`
6. WA-5 holds → `WaitingAgent{inferred: true}`
7. the deciding source says working: for push, a current open turn or an
   active, unsuspended call that is not `background`; for other sources,
   their latest activity observation is working → `Working`
8. the node has had a state-bearing event (Terms) since it was created or
   revived → `Idle{bg_children}`
9. otherwise → `Unknown`

## Transitions

Every state and transition with its trigger events
([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 1).
Each row is a consequence of DER-1 and cites the rules it follows. "To" is a
state, or "re-derived" when DER-1 picks among several outcomes.

| ID | From | To | Trigger | Guard | Rules |
|---|---|---|---|---|---|
| TR-1 | (new) | `Unknown` | A process scan or a `RelationshipObserved` names a node not in the model | No state-bearing event (Terms) yet; the record is neither discovery-only, nor ended, nor a Codex edge (RET-5) | DER-1, RET-5 |
| TR-2 | (new), `Unknown` | `Idle{n}` | `SessionStarted`; idle observation; any other state-bearing event (Terms), such as a closing-only push event (`ToolEnded`, `TurnEnded`) on a new node | No turn, call or request | DER-1 row 8, RET-6 |
| TR-3 | (new), `Unknown`, `Idle` | `Working` | `TurnStarted`; `ToolStarted` of a call that is neither a wait nor a foreground delegation nor `background`; working observation from the deciding source | No request; WA-5 does not hold | DER-1 row 7, D39 |
| TR-4 | (new), `Unknown`, `Idle`, `Working`, `WaitingAgent{inferred: true}` | `WaitingAgent{inferred: false}` | `ToolStarted` of an explicit-wait tool, or delegating and not background, or a REL-7 change that makes WA-2 true again for an existing active foreground delegation (e.g. losing the link to a finished child) | No request; push decides | WA-1, WA-2, D39 |
| TR-5 | `Working`, `WaitingAgent` | `Idle{n}` | `TurnEnded` of the current turn; `ToolEnded`/`ToolFailed` of the last non-background call with no open turn; idle observation from the deciding source; `ResultReturned` for this node (turn-tagged: only of its current turn, D52) | No request, no remaining wait | DER-1, DER-3, PROC-8, D39 |
| TR-6 | `WaitingAgent{inferred: false}` | re-derived | The wait or delegation call ends or fails; the delegated child stops being live; a REL-7 change: a link or relationship established or retracted, for example a link set late to a child already `Done`, or re-parenting on a late `parentAgentId` | none | DER-1 rows 5 to 8 (another wait, inferred wait, `Working` or `Idle`), REL-7 |
| TR-7 | `Working` | `WaitingAgent{inferred: true}` | A qualifying child becomes a working child (Terms, the WA-5 set); the last non-background call ends while one is working; an unlinked background delegation gets linked (D29), so unknown-mode children qualify again; a REL-7 change makes a working child qualify: a link or relationship established or retracted, or a child's spawn mode changing (for example background → unknown when its link is retracted, or background → foreground when its call's first valid unflagged end record shows it completed, D39) | Push decides; open turn; no unsuspended non-background active call | WA-5, REL-7, D39 |
| TR-8 | `WaitingAgent{inferred: true}` | re-derived | A non-background call starts; no qualifying child is a working child (Terms) any more; a background delegation starts with no linked child, so unknown-mode children stop qualifying (D29); a REL-7 change makes the last qualifying working child stop qualifying: a link or relationship established or retracted, or a child's spawn mode changing (for example unknown → background when a link is established, foreground → background when its call's first valid unflagged end record shows it launched (D39), or a retracted link leaving a background delegation of the current turn unlinked again); the turn ends | none | DER-1 rows 5, 7, 8, REL-7, D39 |
| TR-9 | `Idle{n}` | `Idle{m}` | A direct child becomes or stops being a working child (Terms); a REL-7 change adds or removes a working direct child: a relationship or link established or retracted, for example re-parenting on a late `parentAgentId` | none | WA-4, REL-7 |
| TR-10 | (new), `Unknown`, `Working`, `WaitingAgent`, `Idle` | `WaitingUser` | `PermissionAsked`, `NeedsInput`; screen `blocked` newer than the last push event | none (a `Disconnected` node first reconnects through TR-20) | WU-1 to WU-6 |
| TR-11 | `WaitingUser` | re-derived | Its last request resolves: `PermissionResolved`, `InputResolved`, `ToolEnded`/`ToolFailed` per WU-8, a turn ending or a new turn starting (WU-9), screen not-blocked for a screen request (WU-6) | none | DER-1 rows 4 to 9 |
| TR-12 | `WaitingUser{uncertain: false}` | `WaitingUser{uncertain: true}` | WU-13 deadline passes; a `Correlated` or `Exact` request resolves, leaving only `Uncertain` or marked ones | Every remaining request is `Uncertain` or marked | WU-13, WU-15 |
| TR-13 | `WaitingUser{uncertain: true}` | `WaitingUser{uncertain: false}` | Screen `blocked` clears a WU-13 mark; a new `Correlated` or `Exact` request | none | WU-13, WU-15 |
| TR-14 | (new), any live state | `Done(Finished)` | `SessionEnded`; meta `finished` or `stoppedByUser: true` (D44); Codex `archived`; OpenCode `session.deleted` | (new) only through `SessionEnded` (RET-6); the other triggers never create a node (RET-5) | PROC-7, DER-4, RET-6 |
| TR-15 | `Disconnected` | `Done(Finished)` | Codex child: closed relationship, activity deriving `Idle`, and a known owning process that has exited with no live owner left, all at once, whatever came last | Ownership data exists (none: the child stays live); no reconnect (TR-20) since that exit, which clears the exited-owner fact; an `Exact` owner's exit gives TR-16 instead | PROC-7 |
| TR-16 | any live state | `Done(Exited)` | `ProcessExited` matching an `Exact` owner of the node | pid and start time match | PROC-1, PROC-3 |
| TR-17 | any live state but `Disconnected` | `Disconnected` | `ProcessExited` matching an `Assumed` owner of a node that no process owns with `Exact` certainty | pid and start time match | PROC-2, PROC-3 |
| TR-18 | `Disconnected` | `Done(Stale)` | PROC-4 deadline: the later of the exit `ts` and the last state-bearing event (Terms) `ts`, plus 2 h | The deadline has passed at the fold step (ORD-8) | PROC-4, DER-2, ORD-8 |
| TR-19 | `Idle` (returned child) | `Working` | `TurnStarted` on the same node: Codex later turn ([#54](https://github.com/SofianeToumert/swarmalade/issues/54)), OpenCode `task_id` resume ([#57](https://github.com/SofianeToumert/swarmalade/issues/57)) | none | PROC-8, JOIN-1 |
| TR-20 | `Disconnected` | re-derived | A state-bearing event (Terms) with `ts` after the exit | Not a discovery-only, relationship or metadata-only row (a Codex `threads` poll never reconnects) | PROC-6 |
| TR-21 | `Done(*)` | re-derived | A revival trigger | none | PROC-5, DER-4 |
| TR-22 | `Done(*)` | `Done(*)` | Any other event | none | PROC-6 |
| TR-23 | any live state | re-derived | Another source first decides after the push deadline, at the deadline or at its first later activity observation (SRC-3); or a new push event after the deadline | none | SRC-2, SRC-3, DER-2 |
| TR-24 | (new), `Unknown`, `Idle` | `WaitingAgent{inferred: true}` | `TurnStarted` while a qualifying direct child works | No request; push decides; no unsuspended non-background active call | WA-5, DER-1 row 6, D39 |

## waiting_user

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| WU-1 | `PermissionAsked` with a call id adds a request on that call, certainty `Exact`. | Which providers send one: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-2 | Without a call id, the request goes to the most recent active call on the node with the same tool name and no request yet. One candidate → `Correlated`. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-3 | Two or more candidates → certainty `Uncertain`; the request keeps its candidate set (D14, user decision). A candidate's `ToolEnded`/`ToolFailed` removes that call from the set; the request resolves when the set is empty, by WU-7, by its turn ending (WU-9) or by WU-10. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-4 | No candidate → request with no call, certainty `Correlated`, resolvable only by WU-7, WU-9 (its turn ending or, with no turn tag, the next new turn), WU-10 or the node entering `Done` (DER-4). This happens with `--minimal` hooks, where non-delegating tools have no `PreToolUse`. D6. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-5 | `NeedsInput` adds an input request with no call. Claude AskUserQuestion is a permission request, not `NeedsInput`: S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) saw `PreToolUse` of AskUserQuestion, then `PermissionRequest` with `tool_name` `AskUserQuestion` (WU-2 `Correlated`) and, if unanswered for about 6 s, a `permission_prompt` Notification (WU-14). Answering fired `PostToolUse` of the call (WU-8 resolves it as Approved, read as answered). Esc fired `Interrupt` `permission_denied` (WU-7). | Claude MCP elicitation (`elicitation_dialog`): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25), it needs an MCP server and cannot be triggered under `--strict-mcp-config` without a stub server; OpenCode `question.asked` payload: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-6 | Screen requests (D17). A screen `blocked` observation newer than the node's last push event adds one screen request (`Uncertain`) only if the node has no provider request; at most one per node. A screen request carries no turn tag. A screen not-blocked observation removes it at once; so do a new turn starting (Terms, WU-9) and `SessionEnded` (WU-10). | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| WU-7 | `PermissionResolved(C)` / `InputResolved` remove the matching request. A `PermissionResolved(C)` whose `C` is in an `Uncertain` request's candidate set resolves that request (the resolution names the asking call). D16. A `PermissionResolved` without a call id (Claude `Interrupt` with `reason: permission_denied`, D40) resolves a request as Denied only when there is exactly one eligible request: an outstanding permission request on the node, tagged with the current turn, whose certainty is `Correlated` and that has a call (WU-2). It resolves nothing when there is none or more than one, or when the node's current-turn requests include an `Uncertain` one (WU-3) or a call-less one (WU-4). With no open turn, no request is eligible. The same record's `TurnEnded` cancels only remaining requests tagged with the ending turn (WU-9). Its rank (ORD-2 rank 5) applies it before that `TurnEnded` (rank 8), and an untagged resolution belongs to the current turn (LATE-5), so it never touches an earlier or newer turn's request (LATE-4). It leaves no tombstone (LATE-3). S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)): every denial seen had one dialog open, so exactly one eligible request. | Claude `PermissionDenied`: docs-sourced; observed payload and fixture: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25). Denial at a subagent's dialog (whether `Interrupt` fires and which node it names): to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) (not run in S3) | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-8 | `ToolEnded(C)` resolves the request on `C` as Approved; `ToolFailed(C)` as Unknown. For an `Uncertain` request this happens only when `C` is the last call left in its candidate set (WU-3). On Claude, approving at the dialog fires no hook (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10)): the request ends at the call's `PostToolUse` (about 0.7 s after the key for a short command). An approved call that runs long keeps its request until it ends, or until an `Interrupt` ends the turn (WU-9, Cancelled). Fold tests in [#21](https://github.com/SofianeToumert/swarmalade/issues/21) cover this gap. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-9 | Turn-scoped cancellation. Ending a turn (Terms) resolves that turn's requests as Cancelled; an earlier turn's `TurnEnded` resolves only that turn's requests (LATE-4). A new turn starting (Terms: `TurnStarted` of a new turn, such as Claude `UserPromptSubmit`, or LATE-4's implicit start) also cancels every request not tagged with an open turn: requests with no turn tag (screen requests and requests raised with no open turn, with or without a call) and any left on a turn that already ended. This is the cancellation through a new prompt of [#21](https://github.com/SofianeToumert/swarmalade/issues/21). D25, D34. Claude (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10)): an untagged `Interrupt` ends the open turn as Aborted (D40) and cancels that turn’s remaining requests after WU-7. With no turn open, it cancels nothing. Untagged requests remain outstanding until a new turn starts or another WU-11 resolution applies. Deny with feedback fires no `Interrupt`, so the denied call's request ends as Cancelled at the turn's `Stop` (S3 saw `Stop` about 4.7 s after the feedback was submitted, with a new `PreToolUse` in between). Print-mode auto-deny (`--permission-prompts none`) ends the same way. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-10 | `SessionEnded` clears all requests and active calls. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-11 | No event resolves a request except the resolutions in WU-3, WU-6 (a screen not-blocked observation, for a screen request only), WU-7, WU-8, WU-9 and WU-10, and the node entering `Done` (DER-4). In particular, `ToolEnded` or `ToolFailed` of a call outside the request's call (or candidate set) leaves it outstanding. Test: parallel calls A and B, A asks, B ends, attention stays. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 3) | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-12 | No timeouts: elapsed time never removes a request. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-13 | A provider request is marked uncertain when herdr reports not-blocked continuously for more than 15 s. The timer starts at the `ts` of the first not-blocked screen observation after the later of the request's raise and the last `blocked` observation; the deadline is that `ts` + 15 s. The request stays outstanding. A later `blocked` observation clears the mark. D8, D17. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| WU-14 | A Claude `permission_prompt` Notification never raises a request; with or without a matching request it changes nothing but `last_event_at` (Terms). It is not a push event: it does not move the SRC-2 push deadline, does not end SRC-3 suspension, and does not make a screen `blocked` observation older than the last push event (WU-6). Lag (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10), Claude Code 2.1.347, macOS, tmux, one shared monotonic clock): over n = 5 unanswered permission dialogs, the Notification reached the hook 6017 to 6027 ms after `PermissionRequest` (median 6020 ms), and 5938 to 6047 ms after the dialog was first seen on screen (median 5991 ms; screen polls at most 116 ms apart at the first dialog, so render times are accurate to that). An unanswered AskUserQuestion dialog gave 6016 ms. No Notification fired when the dialog was answered first (14 runs, answered 0.05 to 3.2 s after the request). A keystroke that leaves the dialog open (one Ctrl-C, or an arrow key) defers it to the next 6 s check: S3 saw it about 12.0 s after the request. The Notification names no call and no `agent_id`, a subagent's included (privacy.md CLH-6). | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |
| WU-15 | `WaitingUser{uncertain}` is true when every outstanding request is `Uncertain` or marked by WU-13. | | [#21](https://github.com/SofianeToumert/swarmalade/issues/21) |

The target of under 1 s from a `PermissionRequest` hook to attention on screen
is not a fold rule: QA measures it end to end.

## waiting_agent

[#6](https://github.com/SofianeToumert/swarmalade/issues/6) allows `WaitingAgent{inferred: false}` only for WA-1 and WA-2. WA-5's
inferred variant comes from [#22](https://github.com/SofianeToumert/swarmalade/issues/22), restricted so it
never contradicts WA-3 (D15, D29).

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| WA-1 | An active call to an explicit-wait tool → `WaitingAgent{inferred: false}`. Codex (S7, D53): `wait_agent` (V2, hooks name it `collaborationwait_agent`) and `multi_agent_v1wait_agent` (V1, as hooks see it). Claude has none: S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) found no documented built-in explicit-wait tool on 2.1.348 in the configurations examined (`TaskOutput` removed in v2.1.277; every candidate's disposition is in D46). Claude waits through `run_in_background` plus a notification turn, or through a foreground Bash poll, which is a `Working` call (DER-1 row 7); `Monitor` ends its call at once. D46. | Codex wait wakes not elicited: to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52) (D53) | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-2 | An active call with `delegating && !background` → `WaitingAgent{inferred: false}` while its child (the child linked to the call, REL-6) is live or not yet known. For Claude, `background` is the call's effective background flag while the call is active (REL-7, D39): a delegation whose unflagged starts carry no `run_in_background` waits explicitly while the call is active, that is at the latest until its first unflagged `ToolEnded` or `ToolFailed`, which closes the call whatever its `launched` (TR-6, DER-1); the other call-ending rules (DER-3, DER-4, WU-10) and the child's `Done` end the wait too. When the first valid unflagged end has `launched: true`, it makes the linked child background from then on (D39). A flagged record never changes this: it neither closes the call nor sets a flag (JOIN-4). | OpenCode `task`: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-3 | A background delegation (`delegating && background`) never makes its parent `WaitingAgent` directly. Through WA-5 it never does so by its linked child, a known background child, nor, within the turn it was started in, by an unlinked unknown-mode child: while it was started in the current turn and is not yet linked to its child (REL-6), unknown-mode children do not qualify (D29). Across turns D29 applies as written: from the next turn on the call no longer stops unknown-mode children from qualifying, so its child, still unlinked and of unknown spawn mode, can trigger an inferred wait. For Claude, a background delegation is one whose effective background flag (REL-7, D39) is `true`. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 4) | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-4 | A node that derives `Idle` gets `bg_children` = number of direct children whose state is `Working`, `WaitingUser` or `WaitingAgent`, whatever their spawn mode. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 4) Background Bash shells, `Monitor` watches and Claude tasks are not nodes, so they never count (D46, D47); D48's background facts are display-only. The registry `shell` status (D41) stays the only activity signal of a running shell after the push deadline. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-5 | Inferred wait (D15, user decision): push decides, the current turn is open, there is no unsuspended active call that is not `background`, and at least one qualifying direct child is a working child (Terms: `Working`, `WaitingUser` or `WaitingAgent`, the same set as WA-4) → `WaitingAgent{inferred: true}`. A qualifying child was spawned by a delegation call that was not `background`, or has unknown spawn mode (no linked spawn call, for example an `Inferred` relationship). An unknown-mode child qualifies unless the parent started, in the current turn, a background delegation that is not yet linked to a child; while such a call exists (started in the current turn and not yet linked, whether it has ended or not), unknown-mode children do not qualify (D29, user decision). Known background children never qualify: with only those working, the parent derives `Working` while its turn is open and `Idle{n}` once it ends. A linked Claude child's spawn mode follows its call's effective background flag (REL-6, REL-7, D39), so it is never an unknown-mode child here. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-6 | For explicit waits, select the most recently started call currently satisfying WA-1 or WA-2 (ties by ORD-1). `on` names that call's wait target (WA-1) or linked child (WA-2), or is absent if unknown. For WA-5, `on` names the qualifying child that most recently became a working child (Terms, the WA-5 set). Otherwise it is absent. D23. Codex (D53): V2 `wait_agent` has no target, so `on` is absent; V1 `multi_agent_v1wait_agent` names it the sole live target among its `targets` and leaves it absent while two or more are live. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| WA-7 | A node is flagged "needs you below" when any descendant through winning relationships (open or closed, REL-5) is `WaitingUser`. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |

## Relationships used by state rules

WA and RET rules depend on parentage; these are the relationship rules they
read.

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| REL-1 | A node's parent is its winning relationship: highest confidence (`Exact` > `Correlated` > `Inferred`), ties to the earliest. For Claude, apply REL-7’s cycle check before ranking. Every remaining relationship competes, closed ones included (REL-5). A derived relationship (REL-7) exists only while its derivation holds: while it does not, it is retracted (not closed) and drops out. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-2 | A child whose immediate parent is unknown attaches to its root session as `Inferred` until a better relationship arrives. Codex (S7, D50): the immediate parent is the child's `session_meta.source.subagent.thread_spawn.parent_thread_id`, `Exact`; its kept hook fields carry the root's `session_id` and no parent (`SubagentStop.transcript_path` names the spawner's rollout, but it is a path dropped under privacy.md CXH-1 and comes at the end of a child turn, D50), so a hook-only Codex child stays `Inferred` to the root until the rollout or db record arrives. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-3 | `RelationshipClosed` does not end the child (see PROC-7 for Codex). | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-4 | Spawn depth never picks a parent. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-5 | A closed relationship stays eligible under REL-1 and still counts for WA-4, WA-5 and WA-7; the child's own state decides. D22. A retracted REL-7 relationship is not closed: it no longer exists and is not eligible. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-6 | A child's spawn mode (background, foreground, unknown) comes from the delegation call linked to it (Claude: REL-7, where the link must survive disagreement and cycle checks, with spawn mode from that call incarnation’s effective background flag, D39: background while it is `true`, foreground while it is `false`). A child with no linked call has unknown spawn mode. Spawn mode and links feed WA-3 and WA-5 (D29). Codex (S7, D50, D51): the call link is the spawner's spawn record whose id is the hook `tool_use_id` (V2 `SubAgentActivity` `started`, `agent_thread_id`; V1 `CollabAgentToolCall` `spawn_agent`, `receiver_thread_ids`), and spawn mode is background. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) |
| REL-7 | Derive Claude parent relationships and call links within each root `session_id` after every fold step, following [Claude correlation](#claude-correlation) below. Spawn depth plays no part (REL-4). Evidence: [#8](https://github.com/SofianeToumert/swarmalade/issues/8) (spike S1) on Claude Code 2.1.346, where, for the root session and its subagents, `parentAgentId` was observed only at spawn depth 2 and deeper (children of the root have none and correlate to the root). A teammate's subagent has spawn depth 1 and a `parentAgentId` naming the teammate (S2), which privacy.md CLM-1 drops. S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) on the same version settled the background flag (D39) and confirmed the subagent id shape for general-purpose, Explore, custom, fork, nested, internal and teammate-spawned subagents; a Claude version change could alter the id form. D37, D39. | | [#19](https://github.com/SofianeToumert/swarmalade/issues/19) (correlation, parent claim, retraction, siblings, nested), [#20](https://github.com/SofianeToumert/swarmalade/issues/20) (ordering and late records), [#26](https://github.com/SofianeToumert/swarmalade/issues/26) (meta claims and polls) |

### Claude correlation

**Call lifetime (REL-7).** Process evidence in ORD-1 order within the root
session. For each tool-use ID T, use one initial incarnation, even if a
claim or end arrives before a start. Only a start that opens a new call
under LATE-2 advances T to a fresh incarnation. An ignored start leaves
the boundary unchanged. The incarnation is internal to the fold. Apply the same lifetime and
earlier-turn assignment to SendMessage records for `MessageSent` deduplication.

- Assign each delegating `ToolStarted`, `ToolEnded` or `ToolFailed` naming T
  to the current incarnation, including records that LATE-1 or LATE-4
  prevents from opening or closing a call. Evidence explicitly tagged to
  an earlier turn stays with the latest incarnation for T in that turn
  (LATE-4). If none exists, keep that evidence separate from the current
  turn under the earlier turn tag.
- Each such **delegation record** names the subagent identified by
  `agent_id`, the root for an unflagged record without that field, or
  an unknown origin for a flagged record (JOIN-4).
- Bind a child's **call claim** to the current incarnation when its meta
  `toolUseId` first appears or changes. Repeated polls with the same ID
  keep the original binding even when other fields change. A replacement
  claim removes the old one. Previous incarnations retain their own
  evidence and links under the same retention rules.

**Background flag (REL-7, D39).** Each incarnation keeps a start flag and an
effective background flag, alongside its delegation records. Only unflagged
delegation records feed either flag:

- The **start flag** is the explicit `run_in_background` of the earliest
  unflagged `ToolStarted` of the incarnation, in ORD-1 order, that carries
  the field. When no unflagged `ToolStarted` of the incarnation carries it,
  the start flag is `false` (foreground). End records (`ToolEnded`,
  `ToolFailed`) never supply the start flag. An absent field is never read
  as background on its own.
- The **effective flag** is the start flag until the first valid unflagged
  end record of the incarnation in ORD-1 order: an unflagged `ToolEnded`
  carrying `launched` (privacy.md CLH-13). From that record on it is what
  the end shows: `launched: true` gives `true`, `launched: false` gives
  `false`.
- An unflagged end record without a valid `launched` (missing, malformed or
  outside the closed set, FLD-9) and an unflagged `ToolFailed` change
  nothing. When several valid unflagged end records disagree, the earliest
  in ORD-1 order wins and later ones are ignored.
- Flagged records (JOIN-4) are never flag evidence. A flagged record stays a
  delegation record for correlation, naming an unknown origin, but its
  `run_in_background` never sets the start flag and it is never a valid end
  record, whatever its `launched`. This holds wherever it sorts in ORD-1
  order and whether the call is active, ended or not yet started.
- The incarnation rules above apply: an end that arrives before any start
  belongs to the initial incarnation; only a LATE-2 start
  opens a fresh one, and an ignored start (LATE-1) leaves the boundary
  unchanged but, being assigned to the incarnation, still counts for its
  start flag; earlier-turn evidence (LATE-4) stays with the latest
  incarnation for T in that turn.

| Start flag | Unflagged end evidence of the incarnation | Effective background flag |
|---|---|---|
| `true` | none yet, `launched: true`, or `ToolFailed` | `true` |
| `true` | `launched: false` (ran in the foreground anyway) | `true` until the end record, `false` from it on |
| `false` (explicit) | none yet, `launched: false`, or `ToolFailed` | `false` (foreground, WA-2) |
| `false` (explicit) | `launched: true` (moved to the background) | `false` until the end record, `true` from it on |
| `false` (no unflagged start carries the field) | none yet | `false` (foreground, WA-2) |
| `false` (no unflagged start carries the field) | `launched: true` | `false` until the end record, `true` from it on |
| `false` (no unflagged start carries the field) | `launched: false`, or `ToolFailed` | `false` |
| any | an end without a valid `launched` (FLD-9 dropped) | as if there were no end evidence |
| any | several valid end records disagree | the earliest in ORD-1 order decides; later ones are ignored |

Flagged records never appear in this table: a flagged start or end, with any
`run_in_background` or `launched`, leaves both flags as the unflagged
records alone give them.

Every change of the effective flag is a REL-7 change for TR-7 and TR-8, and
the linked child's spawn mode follows it (REL-6). Evidence ([#9](https://github.com/SofianeToumert/swarmalade/issues/9), spike S2, Claude
Code 2.1.346): an absent field ran in the background for the root's calls in
`-p` and interactive sessions, and in the foreground for a subagent's own call
and with background tasks disabled; explicit `true` and `false` were honoured
when sent. A call without the field therefore waits explicitly (WA-2) at the latest
until its first unflagged end (other call-ending rules, e.g. DER-3, DER-4,
WU-10, or the child's `Done`, can end the wait earlier); when the first valid
unflagged end has `launched: true`, it makes the linked child background from
then on (D39).

A delegation record is relationship evidence, not an activity fact: DER-3 and DER-4 do not remove it. It goes only when its originating node is dropped (RET-3); a record with an unknown origin goes when the root session node of its scope is dropped, or when a drop leaves no node of its scope in the model (both RET-3), whichever comes first.

**Candidate relationships (REL-7).** A child's **parent claim** comes
from the current meta `parentAgentId` after CLM-1 and CAP-7 validation.
Skip a file with an invalid child ID. A missing or invalid parent ID gives
no parent claim. A new observation replaces the previous parent claim.

1. Within each incarnation, correlation holds if exactly one child claims
   it and at least one delegation record exists, with all records naming
   the same known origin. Otherwise there is no correlation or call link.
2. A parent claim proposes an `Exact` edge to that parent. Correlation
   proposes a `Correlated` edge to the origin and a link to the call.
   If both name different parents, discard both edges and the link.
   Ambiguity alone leaves the `Exact` candidate eligible.
3. Before REL-1 selection, consider all remaining child-to-parent edges
   together. Reject every edge whose parent can reach its child in this
   graph, including self-edges. Remove any corresponding call link.
   Evaluate all paths before removing any edge so traversal order cannot
   decide which edges survive.
4. Apply REL-1 to surviving edges and REL-2 when none remain. A lost
   relationship is retracted (REL-5). An unlinked child has unknown spawn
   mode (REL-6). Rebuild candidates from retained evidence at each step
   so corrected claims can restore edges and links before DER-1 runs.

## Process, done and revival

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| PROC-1 | `ProcessExited{pid, proc_start}` → `Done(Exited)` for every live node in that process's `Exact` ownership set. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 5) | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PROC-2 | The same exit → `Disconnected` for live nodes that process owns with `Assumed` certainty and that are owned by no process with `Exact` certainty. The exit of a process holding only an `Assumed` record changes nothing while another process holds an `Exact` record of the node (D42). Nodes with no ownership by that process are unaffected. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 5) | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PROC-3 | An exit matches an owner only on both `pid` and `proc_start` (pid reuse). | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PROC-4 | `Disconnected` → `Done(Stale)` at the stale deadline: the later of the exit `ts` and the node's last state-bearing event (Terms) `ts`, plus 2 h. It applies at its place in ORD-1 order (ORD-8); `state_since` is that deadline (DER-2). | | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |
| PROC-5 | Revival triggers revive the same `NodeKey`, never a new node: `SessionStarted` (resume) or a new turn starting (Terms: `TurnStarted`, or LATE-4's implicit start) with `ts` after the node became `Done`; Claude meta `revivedAt` per D43; OpenCode `task_id` resume. DER-4 applies: nothing from before the end is restored. The generic `TurnStarted` trigger is D9 ([#54](https://github.com/SofianeToumert/swarmalade/issues/54) names a later Codex turn). A meta record is scoped by the session directory it sits in: a meta file under another session's directory (a copy, which S4 did not observe) is an ordinary meta record of that scope. If it is `finished` it creates nothing (RET-5); if it is unfinished its relationship claims create an `Unknown` node there (TR-1), and its `revivedAt` revives nothing, since no `Done` node exists in that scope. Neither touches the original scope's node. | OpenCode resume: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| PROC-6 | On a `Done` node, any other event changes no state (TR-22). On a `Disconnected` node, a state-bearing event (Terms) with `ts` after the exit returns it to its derived state (TR-20). Discovery-only, relationship and metadata-only rows are not state-bearing: a Codex `threads` poll never reconnects the node. A reconnect also clears the exited-owner fact that PROC-7's closed edge reads. D10, D32, D35. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| PROC-7 | `Done(Finished)` triggers: `SessionEnded` (Claude `SessionEnd`, `SubagentStop`); Claude meta `finished` or `stoppedByUser: true` (D44; `state_since` is the row's `ts`); Codex `archived`; OpenCode `session.deleted`. Codex closed edge: a child derives `Done(Finished)` once its relationship is closed, its activity facts derive `Idle` (DER-1 rows 4 to 8), and it has a known owning process that has exited (PROC-3 match) with no live owner left, whichever of the three came last; `state_since` is the `ts` of that last one. Missing ownership data never meets the third condition, so a closed edge alone does not mark the child `Done` ([#54](https://github.com/SofianeToumert/swarmalade/issues/54)). An `Exact` owner's exit gives `Done(Exited)` first (PROC-1), so in practice this turns a `Disconnected` child (`Assumed` owner) into `Done(Finished)`. A reconnect (TR-20) clears the exited-owner fact, so a reconnected child needs a new exit before this applies (D32). Mapping every non-process end to `Finished` is D11; making the Codex case a derived condition (so it does not depend on the order of the child's events and the closure) is D28. Codex (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14)): only V1 `close_agent` closed an edge (the update overlaps the call's `PreToolUse` and precedes its `PostToolUse`, 3 of 3); V2 edges stayed `open` (no close tool was used; none is in the 0.178.0 V2 set observed), through exit and resume; `archived` stayed 0 on close, exit and resume, so no Codex `archived` transition was observed. | Codex `archived` source and a V2 close: to confirm in [#53](https://github.com/SofianeToumert/swarmalade/issues/53); OpenCode `session.deleted`: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| PROC-8 | `ResultReturned{child}` does not end the child: it ends the child's open turn, if any, as Completed (ending a turn, Terms: DER-3 ends its calls, WU-9 cancels its requests), so the child derives `Idle` and stays live; a later `TurnStarted` makes it `Working` on the same node (TR-19). D27. Codex V2: the record carries the completed turn, so it ends that turn only while it is current (D52). After a return the same Codex thread took its next turn with no new `session_meta`, no new `threads` row and `archived` 0 (9 of 9 two-turn children). | Codex V1 (no turn id; hazard: a late `<subagent_notification>` would end a later turn): to confirm in [#54](https://github.com/SofianeToumert/swarmalade/issues/54); OpenCode task return: pending S9 ([#51](https://github.com/SofianeToumert/swarmalade/issues/51)) | [#54](https://github.com/SofianeToumert/swarmalade/issues/54), [#57](https://github.com/SofianeToumert/swarmalade/issues/57) |
| PROC-9 | Ownership certainty: `Exact` when the process is known to host exactly that node set (Claude registry `pid` and `procStart` for the session and its in-process subagents, D42; Codex hook parent-process chain with matching start time). `Assumed` otherwise, including any host process that owns more than one root session ([#62](https://github.com/SofianeToumert/swarmalade/issues/62)), a root session that more than one live process claims at once (D42), a Claude process whose registry file is no longer live while another process's live file names the same root (D42), a Codex CLI process that opened a second root (`/new`) and the Codex app-server host (`vscode`, D54). A Claude registry file's `delete` or staleness ends no ownership: the process keeps its owner record until its own exit (PROC-1, PROC-3), and that record turns `Assumed` for good once another process's live file names the same root (D42). D21. | Claude `--bg` session subagents and other subagent kinds: to confirm in [#26](https://github.com/SofianeToumert/swarmalade/issues/26); Codex in the real VS Code extension and on Linux: to confirm in [#62](https://github.com/SofianeToumert/swarmalade/issues/62) | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) |

Registry crash behaviour (S4, [#11](https://github.com/SofianeToumert/swarmalade/issues/11), Claude Code 2.1.347, macOS): a
`kill -9` leaves `<pid>.json` with its last `status` (`busy` frozen while a
command ran) and fires no `SessionEnd`. Every other observed exit (`/exit`,
double Ctrl-D or Ctrl-C, SIGTERM, a closed terminal, print mode's end) deletes
the file before `SessionEnd`. The next Claude Code start in the same config
deletes registry files whose pid is dead, but keeps a file whose pid is alive
with another `procStart` and one whose live pid is not a claude process; a
`--resume` of the crashed session deletes the stale file and writes its own
(order indeterminate). Two files can name one `sessionId`: a resume of a running session writes a
second live file for the same id (no stale case was observed). The adapter
treats a file as stale when its pid is dead, or alive with a `procStart` that
differs byte for byte, and emits nothing from it (D42), so RET-4 recreates no
ghost. Two cases stay apart:

- (i) The registry was seen live before the crash: its `Exact` ownership is
  already in the model, and the file going stale does not end it (D42), so
  the process scan's `ProcessExited` with a matching pid and `procStart`
  gives `Done(Exited)` (PROC-1, PROC-3). If another process's live file
  names the root first (a `--resume` of the crashed session), the crashed
  process's record is `Assumed` (D42), so its `ProcessExited`, even one the
  scan reports after the new process's `SessionStart`, leaves the root and
  its in-process subagents alone (PROC-2).
- (ii) Only the stale file is ever seen (for example swarmalade started after
  the crash): the file is rejected and gives no ownership. With no
  `SessionEnd` and no process data, the session stays live by RET-1.

## Retention

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| RET-1 | A node whose state is not `Done` is never hidden or dropped because of its age or the age of its last event. `Disconnected` nodes age only through PROC-4. ([#6](https://github.com/SofianeToumert/swarmalade/issues/6) acceptance item 6) | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| RET-2 | A `Done` node is hidden from default views once its hide deadline, `state_since` + 30 min, has passed at the fold step (ORD-8). The show-done toggle shows it again. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| RET-3 | A `Done` node is dropped from the model once its drop deadline, `state_since` + 24 h, has passed at the fold step (ORD-8). | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| RET-4 | After a drop, any state-bearing event (Terms: a push event or an activity observation) recreates the node under the same `NodeKey` (RET-5, RET-6). Discovery-only rows, relationships and other non-state-bearing rows never do. D12, D31. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| RET-5 | Node creation by non-push records. An activity observation (SRC-6) that shows a node live creates it, or recreates it after a drop; this is how a live session older than the 7-day log window reappears. A process scan, or a `RelationshipObserved` from a record that is neither discovery-only, nor ended, nor a Codex edge, creates a node not in the model as `Unknown` (TR-1) but never recreates a dropped one (RET-4). Codex `open` edges are relationship facts: they never create a node on their own while no state-bearing event exists for it; they link the node once one creates it (RET-6). D36. Discovery-only records (Codex `threads` rows, OpenCode `session` rows without status) and records that show an ended node (Codex `archived`, meta `finished` or `stoppedByUser: true` (D44), OpenCode deleted) never create or recreate a node: they only annotate nodes already in the model, relationships included. So they never bring back a node the model has seen end, and never leave a permanent live `Unknown` node (RET-1) for a session outside the log window. D20, D31. Codex (S7): the edge row exists before the child's first hook in every observed spawn, so a linked child is linked from its first event. | | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |
| RET-6 | Node creation by push records. A push state-bearing event (Terms) for a node not in the model creates it under its `NodeKey`, and DER-1 derives its state: the "(new)" rows TR-2, TR-3, TR-4, TR-10, TR-14 and TR-24. A closing-only push event (`ToolEnded`, `TurnEnded`) derives `Idle` (TR-2); `SessionEnded` derives `Done(Finished)` (TR-14). After a drop the same event recreates the node (RET-4). D31. Claude task records never create or recreate a node (D47). | Claude `SubagentStop` for an agent that never started: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) and [#22](https://github.com/SofianeToumert/swarmalade/issues/22). S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) saw internal agents fire a valid `SubagentStop` with no `SubagentStart`. Under the current rules that record creates a `Done(Finished)` node (TR-14, PROC-7) attached to the root as `Inferred` (REL-2), shown in default views until RET-2 hides it. Open choice: create no node, or create one hidden from default views at once. | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) |

## Identity joins

| ID | Rule | Status | Planned enforcement |
|---|---|---|---|
| JOIN-1 | Records, except a record JOIN-4 covers (a flagged record never joins the root by `session_id`), join a node by the first matching key, in order: native ids within the scope; herdr `agent_session.value`; `HERDR_PANE_ID`; pid with `proc_start`; (kind, cwd, pid) for process-only nodes. A lower key never overrides a higher match. Claude task records (D47) join no node; they apply to the task fact of their scope (JOIN-3). | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| JOIN-2 | The pid-based keys (4 and 5) join only when exactly one node matches. With several matches (a shared host, [#62](https://github.com/SofianeToumert/swarmalade/issues/62)) the key is skipped and the next one is tried; if none is left, the record creates no join and only updates ownership (PROC-9). D21. | | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| JOIN-3 | Task facts are keyed `task:<task_id>` within their root session scope, so two sessions' task `1` are distinct (D47). S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348) observed decimal ids numbered per task list from `1`. A solo session's list is `tasks/<session id>/`: two sessions, one after the other and at the same time, each created task `1` (3 of 3 runs), so the scoping is needed. `--resume` of a session continues its list (the next task was `2`, 3 of 3). A subagent's tasks go to its root session's list. Lists shared across sessions (`CLAUDE_CODE_TASK_LIST_ID`, `tasks/<list id>/`; team lists `tasks/session-<8>/`, S2) number across their sessions, and S6 saw session B complete session A's task (`TaskCompleted` with A's id under B's `session_id`, 3 of 3): keyed by session, that completion names a key B never created. | Shared-list fold outcome: to confirm in [#63](https://github.com/SofianeToumert/swarmalade/issues/63) | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) |
| JOIN-4 | A Claude record flagged `agent_id_invalid` (privacy.md CLH-1, CAP-7, including a missing required ID) never joins an agent node. It neither creates, ends nor revives an agent node, cannot directly change agent activity, requests or calls, and never falls back to the root session (no `agent_id` does not mean the root here). An in-process teammate's events are flagged records: on Claude Code 2.1.346 (S2, [#9](https://github.com/SofianeToumert/swarmalade/issues/9)) they carry the lead's `session_id` and an `agent_id` of the form `a<teammate name>-<16 hex>`, which never has the subagent id shape (privacy.md CLH-1). A flagged `TaskCreated` or `TaskCompleted` applies to the task fact `task:<task_id>` in its session scope (JOIN-3, privacy.md CLH-8) by D47 only, changing no node and no root state; no owner or relationship is taken from the record, and nothing keyed by agent applies. S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348, T4) saw what a teammate's task event carries: the lead's `session_id`, an `agent_id` `a<name>-<16 hex>`, `agent_type` equal to the name, and `teammate_name` and `team_name` (both dropped, privacy.md CLH-9). A subagent's task events carry a subagent-shaped `agent_id` and are flagged too (privacy.md CLH-1). A teammate ending its turn with an `in_progress` task fires `TaskCompleted` for it (the documented implicit completion), once per such turn end, while the task file stays `in_progress`; under D47 the key becomes `completed` at the first and the repeat changes nothing. Since it changes no calls, a flagged `ToolEnded` or `ToolFailed` leaves no tombstone (LATE-1) and closes nothing. For a delegating tool it supplies unknown-origin evidence (REL-7) for correlation only: it is never background-flag evidence, so its `run_in_background` never sets a start flag and its `launched` never sets an effective flag (REL-7, D39). A teammate's own subagents keep subagent-shaped ids and join as ordinary subagent nodes; their delegation records from the teammate are unknown-origin evidence, and their meta `parentAgentId` (the teammate id) fails the shape, so they attach to the root (REL-2). This can retract a link and change derived state through DER-1 (including TR-4) without closing the call. D38. | No JOIN or task rule ties a task fact to the agent that reports it, so there is no conflict; the conservative reading is taken: only the task rules can touch the task fact, no agent facts change directly, and calls and requests stay unapplied. Teammate modes other than in-process: to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25) and [#26](https://github.com/SofianeToumert/swarmalade/issues/26); a teammate whose events carry no `agent_id` would name the root (privacy.md CLH-1) | [#19](https://github.com/SofianeToumert/swarmalade/issues/19), [#25](https://github.com/SofianeToumert/swarmalade/issues/25) |

### Claude acceptance cases

Use one root session and distinct valid subagent IDs A, B and C. For each
case, compare canonical replay with reversed delivery of the same keyed
records at the same `now` (ORD-4, ORD-5, ORD-7).

- **CLH-1, CAP-7, JOIN-4, PROC-7.** Supply a valid session ID and omit
  `agent_id` on each of `SubagentStart` and `SubagentStop`. Capture flags
  both. Replay must also flag raw records lacking the flag. Neither event
  creates, revives or ends the root. An ID-less `SessionStart` still
  starts the root, and a valid `SubagentStop` for A ends only A.
- **REL-1, REL-7, WA-5, WA-7.** Try parent claims A → A, A → B → A and
  A → B → C → A separately. Every cycle member falls back to the root.
  Repeat with a matching delegation record and call claim on A's edge.
  No link survives on that edge and no member counts itself as a child
  or descendant. In the three-node
  case, remove C's parent claim. A → B → C and A's link return.
- **LATE-1, LATE-2, REL-6, REL-7, WA-2.** A background delegation end
  for inactive T leaves a tombstone. Finished A claims T. A start at
  exactly ten minutes is ignored. A foreground start one second later
  waits explicitly, even after another poll of A. B's new claim links
  B alone to the new call. A retains its old background link.
- **JOIN-4, REL-7, TR-4, WA-2.** With push deciding and no request,
  an active foreground delegation linked to finished A leaves the parent
  `Working`. In separate runs, add either B's claim to the same call or
  a flagged delegating `PostToolUseFailure` naming that call. Both unlink
  A and leave the call open. The parent returns to
  `WaitingAgent{inferred: false}` without another start.
- **REL-6, REL-7, WA-2, WA-5, D39.** A root delegation T without
  `run_in_background` starts: the parent waits explicitly. Its `ToolEnded`
  carries `launched: true` and A claims T: the call ends, A has background
  spawn mode, and the parent derives `Working` while its turn is open even
  while A works. Repeat with `run_in_background: false` and `launched: true`
  (same result from the end on), and with `run_in_background: true` and
  `launched: false` (A is foreground from the end on and qualifies under
  WA-5). A second end with the opposite `launched` changes nothing. Deliver
  the end before the start: the result is the same.
- **JOIN-4, REL-7, WA-2, D39.** A root delegation T starts unflagged
  without `run_in_background`: the parent waits explicitly. A flagged
  `ToolEnded` naming T carries `launched: true`; in separate runs it sorts
  before the unflagged start and after it, with no unflagged end yet. In
  both runs it leaves no tombstone, closes nothing and sets neither flag:
  the effective flag stays `false` and the parent stays
  `WaitingAgent{inferred: false}`. A flagged `ToolStarted` naming T with
  `run_in_background: true`, sorted before the unflagged start, changes
  nothing either.
- **WA-2, WA-6.** Foreground delegations A and B start in that order
  with live linked children. When B's child reaches `Done` before B's
  `ToolEnded`, the parent still waits explicitly and `on` switches from
  B's child to A's child.
- **LATE-1, LATE-2, REL-7, MessageSent.** A delivered end for inactive T
  and its duplicate at the same timestamp emit one `MessageSent`. A start
  ten minutes later is ignored. A start eleven minutes after the tombstone
  opens a new incarnation whose delivered end emits a second `MessageSent`.
  A delivery for T in another root session counts independently.
- **CLH-1, JOIN-4, MessageSent.** A teammate `PreToolUse` of SendMessage with
  `agent_id` `ademo-worker-00000000000e0001` and a `PostToolUse` with
  `send_outcome: delivered`: both are flagged, no agent node is created, the
  root is untouched, and no `MessageSent` is emitted.
- **WU-7, WU-9, LATE-3, D40.** One root turn, a `PreToolUse` of Bash A and
  a call-less `PermissionRequest` for Bash (`Correlated` to A). An untagged
  `Interrupt` with `reason: permission_denied` resolves A's request as
  Denied, then ends the turn as Aborted; A ends by DER-3. In separate runs:
  two requests outstanding in the turn (Bash A and Read B), or one
  `Uncertain` request (two Bash candidates), or one call-less request
  (WU-4): the `Interrupt` resolves none as Denied and all end Cancelled.
  With `reason: stop`, the request ends Cancelled. An `Interrupt` sorting
  after a new `TurnStarted` never touches the earlier turn's request, which
  that new turn already cancelled (WU-9). A request raised after the
  `Interrupt` is not dropped (no tombstone). Deliver the records in reverse:
  the result is the same.
- **LATE-5, WU-7, WU-9, D40.** With `UserPromptSubmit` missed and no turn
  open, an untagged `PreToolUse` of Bash A and an untagged `PermissionRequest`
  for Bash leave a correlated request with no turn tag. An untagged
  `Interrupt` with `reason: permission_denied` leaves A active and the
  request outstanding. The node stays `WaitingUser`. Repeat with
  `reason: stop` for the same result. In both runs the next
  `UserPromptSubmit` cancels the request (WU-9).
- **ORD-2, WU-7, WU-8, D40.** A `PermissionDenied` for A at the same `ts` as
  A's request yields `PermissionResolved{A, Denied}` and
  `ToolFailed{A, permission_denied}`: the request ends Denied, not Unknown,
  and A ends. With the `PermissionDenied` sorting before the request
  (an earlier `ts`), the resolution leaves a tombstone on A (LATE-3) and
  `ToolFailed` ends A, so the call-less request that follows has no active
  candidate (WU-2): it becomes a call-less `Correlated` request (WU-4), is
  not dropped (LATE-3 drops only a request correlated to A), and holds
  `WaitingUser` until its turn ends (WU-9).
- **WU-9, D40.** Deny with feedback: `PreToolUse` A, `PermissionRequest`,
  `PreToolUse` B, `Stop`, with no `Interrupt`. A's request stays outstanding
  until `Stop` and then ends Cancelled.
- **SRC-6, SRC-2, D41.** With push past its deadline, a registry `shell`
  observation derives `Working`, and so does `busy`; `idle` derives `Idle`.
  A `waiting` or unknown status changes nothing.
- **PROC-1, PROC-3, PROC-9, D42.**
  - A live registry file gives `Exact` ownership of the root and an
    in-process subagent A. `ProcessExited` with the same pid and another
    `procStart` changes nothing. With the byte-equal `procStart`, both go
    `Done(Exited)`.
  - A stale file (dead pid) seen with no earlier live observation emits no
    observation and gives no ownership: the root stays live (RET-1), and a
    dropped root is not recreated (RET-4).
  - After a session id switch in the file (`/clear`), an exit ends the new
    root `Exact` and leaves the old root untouched.
  - Two live files with different pids name the same root: the root's
    ownership is `Assumed`, so one process's exit gives `Disconnected`, not
    `Done(Exited)` (PROC-2), and a later event from the other process
    reconnects it (TR-20).
  - One live file, then its `delete`: the process keeps its `Exact`
    ownership (D42), so a still-live in-process subagent A goes
    `Done(Exited)` at that process's `ProcessExited` with the byte-equal
    `procStart` (S4 O23: `/exit` left a background subagent running with
    no `SubagentStop`).
  - One live file, then its `delete` or staleness, then a second process's
    live file naming the same root (for example `kill -9` or `/exit`, then
    `claude --resume`): the first process's record is `Assumed` from that
    observation on (D42), so its `ProcessExited` with `ts` after the second
    process's `SessionStart` leaves the root and its in-process subagents
    unaffected (PROC-2); the second process's later exit with no
    `SessionEnd` gives `Done(Exited)` (PROC-1).
  - Two live files, then the second file's `delete` (registry fixture
    `resume-running` seq 22, S4 O20): one live file names the root, so
    its process owns the root `Exact` again from that observation on
    (D42). Synthetic: if that remaining process then exits with no
    `SessionEnd` (for example `kill -9`), its `ProcessExited` with the
    byte-equal `procStart` gives `Done(Exited)`; the deleting process's
    own exit changes nothing (PROC-2 applies only to a node no process
    owns with `Exact` certainty). The
    synthetic case omits the deleting process's `SessionEnd`
    (`resume-running` seq 23): under PROC-7 as written that `SessionEnd`
    would end the root `Done(Finished)` first (pending
    [#22](https://github.com/SofianeToumert/swarmalade/issues/22)).
  - The observed `resume-running` sequence: seq 22 the second process's
    `delete`, seq 23 a `SessionEnd` (`prompt_input_exit`) naming the root
    while the first process still runs (the payload does not say which
    process sent it), seq 24 the first process's `delete`, seq 25 its
    `SessionEnd`. Outcome: the root is `Done(Finished)` at seq 25 at the
    latest (PROC-7), before the first process exits, so its later
    `ProcessExited` changes nothing (TR-22). Fold outcome of seq 23
    (PROC-7 would end the root `Done(Finished)` while a live process still
    owns it): to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22) (pending markers, D42).
- **PROC-5, PROC-7, RET-5, TR-1, D43.**
  - (a) A meta row with `finished: true` ends A; a later row without
    `finished` whose `revivedAt` is newer than A's `Done` `state_since`
    revives A under the same key with empty facts (DER-4).
  - (b) The same row repeated with the same `revivedAt` changes nothing.
  - (c) A `revivedAt` equal to, or older than, the `Done` `state_since`
    changes nothing.
  - (d) One row with a newer `revivedAt` and `finished: true` leaves A
    `Done(Finished)` with its `state_since` unchanged (D43 revives only on a
    row whose `finished` is not `true`); repeating that row changes nothing.
  - (e) After revival, a `SubagentStart` for A changes nothing more, and a
    `SubagentStop`, or a meta row with `finished: true`, ends A again.
  - (f) A meta row without `finished` and without a `revivedAt` newer than
    the finish (a SendMessage revival) revives nothing by itself.
  - (g) A copied **finished** meta under another session scope creates no
    node; a copied **unfinished** meta there creates an `Unknown` node in
    that scope (TR-1), and its `revivedAt` revives nothing; the original
    scope's A is unchanged in both.
  - (h) Deliver the rows in reverse order: same result.
- **PROC-7, RET-5, D43, D44.** (meta fixture `stop-and-revive`, S4 O25)
  - (a) A live A; a meta row with `stoppedByUser: true` and no `finished`
    ends A `Done(Finished)` with `state_since` the row's `ts`, with no
    `SubagentStop`. Repeating the row changes nothing.
  - (b) The same row for an agent not in the model creates no node, and
    after A is dropped it does not recreate A (RET-5).
  - (c) At step 11, `revivedAt` is newer than A's `Done` `state_since`,
    `stoppedByUser` is false and `finished` is absent. A revives as
    `Unknown` under the same `NodeKey` with empty facts and `state_since`
    set to the row's `ts` (D43, DER-4). At step 12, `SubagentStart`
    moves A to `Idle` and resets `state_since` to the hook's `ts` (DER-2)
    without a second revival. Step 13 removes `stoppedByUser` but keeps
    the same `revivedAt`, leaving A and its `state_since` unchanged.
    A subsequent `SubagentStop` or `finished: true` ends A again.
    Repeating the end or replaying the same `revivedAt` changes nothing.
  - (d) A row with `stoppedByUser: true` and a newer `revivedAt` never
    revives A.
  - (e) Deliver the rows in reverse order: same result.
- **ORD-1, ORD-2, ORD-5, D45.** (ordering fixture `sync-sequential`)
  Every case in this group opens its turn with `UserPromptSubmit`, untagged
  because `prompt_id` is dropped (privacy.md CLH-2), so LATE-5 applies.
  Canonical replay and reversed delivery give the same model: each call is
  active between its hooks, the node is `Working` during the calls and
  `Idle` after `Stop`, then `Done(Finished)` at `SessionEnd` (TR-14).
  With call A's `PostToolUse` at the same `ts` as its `PreToolUse`,
  ToolStarted (rank 3) applies before ToolEnded (rank 7) and A ends with
  no tombstone.
- **ORD-1, ORD-7, D45.** (ordering fixture `async-append-inversion`) A's
  `PostToolUse` is appended before A's `PreToolUse` but stamped after it.
  Live folding, where the late `PreToolUse` line is appended after the
  `PostToolUse` was folded, equals a full refold. `PreToolUse` sorts
  first; A opens and then ends normally, with no tombstone.
- **LATE-1, LATE-6, LATE-2, D45.** (ordering fixture
  `async-timestamp-inversion`, synthetic) A's `PostToolUse` is stamped
  before its `PreToolUse` and leaves a tombstone at the end's `ts`. The
  later start is ignored, A is not active, and the open turn keeps the
  node `Working` until `Stop`, then `Idle`. The window uses event time
  only (LATE-6): delivering the records in any order changes nothing. A
  start for A 10 min + 1 s after the tombstone opens a new call (LATE-2).
- **ORD-5, ORD-7, D45.** (ordering fixture `subagents-parallel`)
  Canonical replay, reversed delivery and live appends of the identical
  keyed records give the same model: A and B each end `Done(Finished)` at
  their `SubagentStop`, and the root's two delegations close at their
  `PostToolUse`.
- **ORD-6.** Two unrelated root sessions (two `sync-sequential` sessions
  with distinct session ids, no shared owner, relationship or join key):
  any interleaving that keeps each session's own order gives the same
  model.
- **LATE-5, ORD-2, D45.** A `Stop` sharing its `ts` with the last
  `PostToolUse`: the call ends first (rank 7 before 8), then the turn
  ends, and DER-3 ends nothing more.
- **DER-3, D45.** (ordering fixture `teardown-async`) The final call's
  async `PostToolUse` never arrives. `Stop` ends the turn and DER-3 ends
  the call; `SessionEnd` ends the root.
- **D46, DER-3, WA-4.** (background fixture `after-stop`) A background
  Bash `PreToolUse`, its `PostToolUse` at launch, then `Stop`: the call
  ends at the Post and the root is `Idle{0}` after `Stop`. The following
  notification turn makes it `Working` (TR-3), then `Idle{0}`. Reversed
  delivery gives the same model.
- **WA-1, D46.** (waits fixture `wait-shell`) A foreground Bash poll call
  active while a background shell runs derives `Working`, not
  `WaitingAgent`.
- **D47, JOIN-1, JOIN-3, RET-6.** (tasks fixture `two-sessions`) Two
  sessions each with task `1` get distinct keys. A task record for a scope
  with no node creates no node. No task record changes any node's state,
  `state_since` or `last_event_at`.
- **D47.** A `TaskCompleted` whose `ts` is earlier than its `TaskCreated`
  (timestamp inversion), and the same records delivered in reverse
  (delivery inversion), both give `completed`. A duplicate `TaskCompleted`
  changes nothing; a later `TaskCreated` never reopens the key (tasks
  fixture `create-complete`: reopen and re-completion).
- **D47, DER-4, RET-3.** A scope's task facts survive the root's revival,
  go with the root's RET-3 drop, and go 24 h after the last task record
  when the scope has no node.
- **D47, JOIN-4.** (tasks fixture `teammate-task`) A flagged teammate
  `TaskCreated` or `TaskCompleted` changes no agent node and no root
  state; it applies to its key only.
- **D48.** (background fixtures `print-wait`, `subagent-shell`,
  `stop-snapshots`, `tasks-stop`) (a) A `ToolEnded` with `bg_task`
  `b0000000a`, then a complete `Stop` with `bg_counts{shell: 1}` and
  `bg_shells{b0000000a}`: the root is `Idle{0}` and the call is marked
  running. (b) A next complete `Stop` with `{shell: 0}` and an empty set
  marks it finished. (c) A next `Stop` with one running shell whose id is
  invalid (partial): the count is 1 and the mark stays running. (d) A
  `Stop` without `background_tasks` (no snapshot): counts and marks
  unchanged. (e) An entry with an unknown status (partial): it is not
  counted and no mark changes. (f) Duplicate ids (partial): no finished
  mark. (g) 33 running shells (partial, set omitted): counts 33, marks
  unchanged. (h) A flagged `Stop`: nothing changes. (i) The root's
  `SessionEnd` marks every launched shell finished and clears the counts.
  (j) Reversed delivery gives the same model. (k) A subagent's
  `SubagentStop` (its `SessionEnded`) leaves the root's counts and marks
  unchanged. (l) A `ToolEnded` with `bg_task` and no prior `PreToolUse`
  creates a launch record; a later complete snapshot listing it marks it
  running. (m) The root is revived (DER-4) with launch records present:
  the records and marks stay; the root is dropped (RET-3): they go, and a
  recreated root has none. (n) Counts-only fallback: the same `Stop`
  sequence as (a) to (i) gives the same counts and no launch record or
  mark.

### Codex acceptance cases

These cases assume the Codex hook mapping that is to confirm in
[#52](https://github.com/SofianeToumert/swarmalade/issues/52): `UserPromptSubmit` opens `TurnStarted{turn_id}`, `PreToolUse`
and `PostToolUse` map to `ToolStarted` and `ToolEnded` by `tool_use_id`,
and `Stop` maps to `TurnEnded{turn_id}`. Real turn ids make LATE-4 and
LATE-5 apply as tagged. Compare canonical replay with reversed delivery of
the same keyed records at the same `now` (ORD-4, ORD-5, ORD-7).

- **ORD-1, ORD-2, ORD-5, D45.** (ordering fixture
  `codex/ordering/sync-sequential`) The same result as the Claude case up
  to `Stop`: the turn `turn_id` is current from `UserPromptSubmit` to
  `Stop`, each call is active between its hooks, and the node is `Idle`
  after `Stop`. It stays `Idle` at `SessionEnd`: the assumed mapping does
  not cover Codex `SessionEnd` ([#52](https://github.com/SofianeToumert/swarmalade/issues/52)), and PROC-7's Codex end trigger
  is `archived`.
- **ORD-1, ORD-7, D45.** (`codex/ordering/async-append-inversion`) Each
  call's `PostToolUse` is appended before its `PreToolUse` and stamped
  after it. Live folding equals a full refold; no tombstone.
- **LATE-1, LATE-6, LATE-2, D45.** (`codex/ordering/async-timestamp-inversion`,
  synthetic) The end stamped before the start leaves a tombstone; the
  later start is ignored and the turn keeps the node `Working` until
  `Stop`. A start 10 min + 1 s after the tombstone opens a new call.
- **LATE-4, LATE-5, LATE-1, DER-3, D45.** (`codex/ordering/sync-sequential`,
  run twice in one session as turns t1 and t2) Three t1-tagged late
  records are stamped after t2's `UserPromptSubmit` and before t2's
  `Stop`: t1's last call C's `PostToolUse`, the `PreToolUse` of a new
  call D, and t1's `Stop`. t2's `UserPromptSubmit` finds t1 current: LATE-5
  ends t1 first and DER-3 ends C. C's late `PostToolUse` (t1, an earlier
  turn) may close only t1's calls (LATE-4); C is no longer active, so it
  leaves a tombstone for C (LATE-1). D's `PreToolUse` opens nothing: no
  call D, and t1 does not become current again (LATE-4). t1's `Stop`
  acts under LATE-4 alone (LATE-5): t2 stays current and the node
  `Working`. No t1 record touches t2's calls (LATE-4). t2's `Stop` then
  ends t2 (LATE-5) and DER-3 ends any of t2's calls still active, so the
  node ends `Idle`, with t1 never current again and no call D. Delivering every
  t1 record after every t2 record gives the same model as canonical
  replay (ORD-5, ORD-7).
- **ORD-5, ORD-7, D45.** (`codex/ordering/subagents-parallel`) Canonical
  replay, reversed delivery and live appends of the identical keyed
  records give the same model. A sub-agent's hooks join its own node by
  `agent_id` (D49, S7 [#14](https://github.com/SofianeToumert/swarmalade/issues/14)), not the root by `session_id`; the case
  asserts only order independence.
- **REL-2, REL-4, D49, D50.** (`codex/nesting/n2-v2`, `n2-v1`, `n3-cli`) Each
  sub-agent's hooks join its own node by `agent_id`, tool hooks by a
  `tool_use_id` of that node's own history; a grandchild's parent is its
  spawning child, never the root its hooks' `session_id` names, and its
  provider depth equals its tree level (2).
- **REL-6, D51.** (`codex/nesting/n1-v2`, `n1-v1`) The spawn call's
  `PostToolUse` ends before the child's first turn ends: the child is
  background, linked to that call by the spawn record.
- **PROC-8, D52.** (`codex/results/r1-v2`, `r4-v2`) The child's completion
  notification ends that child turn; the same thread's follow-up opens a new
  turn on the same node. In `r4-v2` the notification goes to the initiator B
  and the result text to the root; neither ends a root turn.
- **PROC-8, LATE-4, D52.** (`codex/results/r5-synthetic`, **Synthetic**) A
  notification of the child's first turn recorded after its second turn
  started closes only the first turn: the second stays current and the node
  `Working` until its own completion.
- **WA-1, WA-6, D53.** (`codex/waits/w1-v2`, `w3-v2`, `w-v1`) Each wait call
  makes the root `WaitingAgent{inferred: false}` from its `PreToolUse` to its
  `PostToolUse`; `on` is absent for V2 and for a V1 wait while two targets
  are live, and names the sole live V1 target otherwise.
- **PROC-7, RET-5.** (`codex/edges/e1-v2`, `codex/results/r1-v1`) An edge
  row links a node its own events created; V1 `close_agent` closes it
  without archiving the child; a V2 edge stays `open` through exit and resume.
- **PROC-9, D54.** (`codex/hosts/h1-exec`, `h2-cli`, `h3-vscode`, `h4-cli`)
  One exec root per process is `Exact`, and its resume in a new process is a
  new owner told apart by start time; `/new` in one CLI process and the
  app-server's concurrent threads are `Assumed`.
- **DER-3, D45.** (`codex/ordering/teardown-async`) The final call's async
  `PostToolUse` never arrives; `Stop` ends the turn and DER-3 ends the
  call.

## Outside this contract

- Privacy and what the log keeps: `docs/privacy.md` ([#7](https://github.com/SofianeToumert/swarmalade/issues/7)).
- Interaction dedupe and particles: [#44](https://github.com/SofianeToumert/swarmalade/issues/44).
- SQLite access rules: D55, privacy.md RO-7; [#53](https://github.com/SofianeToumert/swarmalade/issues/53), [#57](https://github.com/SofianeToumert/swarmalade/issues/57).
- Display glyphs and layout: the TUI issues.
- Latency and CPU targets: QA.

## Pending markers

| Marker | Issue | What it settles | Rules |
|---|---|---|---|
| S9 | [#51](https://github.com/SofianeToumert/swarmalade/issues/51) (M2) | OpenCode payloads, `task_id` resume, task return | WU-1, WU-5, WA-2, PROC-5, PROC-7, PROC-8, events table |
| S12 | [#35](https://github.com/SofianeToumert/swarmalade/issues/35) (M1) | Fold cost, checkpoints | ORD-7 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | Claude turn ids. S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) saw a mid-turn notification `UserPromptSubmit` reuse the running turn's `prompt_id` (W1, W1i) while back-to-back ones differed (B1m), so whether it ends the first turn depends on CLH-2 keeping `prompt_id` (D46) | LATE-5, events table, D46 |
| to confirm | [#63](https://github.com/SofianeToumert/swarmalade/issues/63) | The Claude task shared-list edge: a `TaskCompleted` keyed by a session that never created the task (`CLAUDE_CODE_TASK_LIST_ID`, team lists; S6 T2s saw B complete A's task) | JOIN-3, D47 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | Claude `Monitor` watches beyond the `-p` session's end, and a `background_tasks` status outside the observed set (S6 saw only `running`) | D46, D48 |
| to confirm | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | Background Bash in `claude --bg` sessions beyond one run (S6 J1: one launch, hook coverage complete, DR-BG indeterminate) | D46 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | Whether a root `Stop` lists a shell started by a running background subagent (S6 B4 ran only a foreground subagent, whose shell stopped with it and was listed only in its `SubagentStop`), and so whether D48 can mark such a launch | D48 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | An observed Claude `PermissionDenied` payload and fixture (the D40 mapping is docs-sourced: S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10), saw auto mode allow the authored command). A subagent's `PermissionDenied` and `PostToolUseFailure` carry its `agent_id` (docs), which privacy.md CLH-1 flags, so they change no call or request (JOIN-4). Denial at a subagent's dialog: whether `Interrupt` fires and which node it names (not run in S3) | LATE-3, WU-7, D40, events table |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25) | Claude MCP elicitation as a `NeedsInput` source (not triggerable under `--strict-mcp-config` without a stub MCP server, so not run in S3) | WU-5, events table |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#22](https://github.com/SofianeToumert/swarmalade/issues/22) | Claude `SubagentStop` with no `SubagentStart` (internal agents) | RET-6 |
| to confirm | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | Codex V1 wait wakes by user input (not run on V1) and Codex behaviour on versions newer than 0.178.0 (U1) or a multi-agent V3 (not in 0.178.0's bundled model catalog) | WA-1, D49 to D53 |
| to confirm | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) | Codex `archived` source and a V2 edge close; `source` kinds beyond S7's (`mcp`) | PROC-7, SRC-6 |
| to confirm | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) | The S8 SQLite behaviour table on Linux (S8, [#15](https://github.com/SofianeToumert/swarmalade/issues/15), ran on macOS only): the Ubuntu CI job runs `crates/adapters/tests/sqlite_ro.rs` on the next push to `main` | SRC-5, D55 |
| to confirm | [#53](https://github.com/SofianeToumert/swarmalade/issues/53) | A writer killed during a checkpoint (not elicited in S8: it cannot be timed without fault injection) | SRC-5, D55 |
| to confirm | [#54](https://github.com/SofianeToumert/swarmalade/issues/54) | The Codex V1 result record (no turn id; a late `<subagent_notification>` would end a later turn under LATE-5) | PROC-8, events table |
| to confirm | [#62](https://github.com/SofianeToumert/swarmalade/issues/62) | Codex ownership in the real VS Code extension (S7 emulated it with the app-server) and on Linux | PROC-9 |
| to confirm | [#52](https://github.com/SofianeToumert/swarmalade/issues/52) | Codex hook mapping assumed by the S5 cases (D45): `UserPromptSubmit` → `TurnStarted{turn_id}`, `PreToolUse`/`PostToolUse` → `ToolStarted`/`ToolEnded{tool_use_id}`, `Stop` → `TurnEnded{turn_id}`. S5 also saw sub-agent tool hooks carry the root's `session_id` with their own `turn_id`, `agent_id` and `agent_type` (which node they join is S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14)). Resolved by D49 (S7 [#14](https://github.com/SofianeToumert/swarmalade/issues/14)): sub-agent hooks join their own node by `agent_id`, so the hazard below no longer applies to the mapping; it is kept as the record of why. Hazard: if the mapping joins by `session_id` alone, a sub-agent's first `PreToolUse` is an event tagged with a turn the root has not seen that opens something, so it starts that turn on the root (LATE-4); LATE-5's implicit end ends root turn t1 and DER-3 ends t1's active calls (the open wait call when it has started; in S5 X5 it started after, and its t1-tagged `PreToolUse` then opens nothing, LATE-4); the root's t1 `Stop` acts under LATE-4 alone (LATE-5), so the root stays `Working` in the sub-agent's turn | events table, LATE-4, LATE-5, DER-3 |
| to confirm | [#25](https://github.com/SofianeToumert/swarmalade/issues/25), [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | Teammate modes other than in-process (tmux, split panes, separate processes): whether their events carry an `agent_id` (privacy.md CLH-1) | JOIN-4 |
| to confirm | [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | The subagents of `--bg` sessions (in-process or not: S4 ran no subagent in one) and the subagent kinds other than general-purpose background and foreground subagents, for registry `Exact` ownership | PROC-9, D42 |
| to confirm | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) | A Claude `SessionEnd` from one of two live processes naming the same root (registry fixture `resume-running` seq 22 to 25): whether it ends the root while the other process still owns it | PROC-7, PROC-9, D42 |
| to confirm | [#22](https://github.com/SofianeToumert/swarmalade/issues/22) | Three Claude registry demotion edges (D42). (a) More than one other live file names the root (several resumers): every claimant is `Assumed`, so a demoted process's late `ProcessExited` finds only `Assumed` owners and sends the root `Disconnected` (PROC-2) while other processes still run it. (b) `kill -9` of one of two live processes: the outcome depends on which is seen first. `ProcessExited` first gives `Disconnected` (both owners `Assumed`); the file going stale first makes the survivor the `Exact` owner, so the exit changes nothing. A `Disconnected` root whose survivor stays idle gets no heartbeat (S4 O9) and can go `Done(Stale)` after 2 h (PROC-4) while it still runs. (c) A background subagent that died with a crashed process stays live under the new process's `Exact` ownership of the root's in-process subagents until that process exits (RET-1), but only when the new process's live file is seen before the crashed process's `ProcessExited`; otherwise PROC-1 ends it `Done(Exited)` through the crashed process's `Exact` record | D42, PROC-2, PROC-9, RET-1 |

S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8)) settled: REL-2 (Claude), REL-6 (Claude), REL-7, WA-2 (correlation), events table.

S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9)) settled: the Claude background flag (D39: DER-1, DER-3, SRC-3, TR-3, TR-4, TR-5, TR-7, TR-8, TR-24, WA-2, WA-3, WA-5, WA-6, REL-6, REL-7, PROC-8, D5, D29, D37; the spawn-mode Terms entry retired), the subagent id shape (REL-7), teammate versus subagent ids (JOIN-4, D38), `MessageSent` and `ToolEnded` (events table). Task effects were left to S6, which settled them (D47).

S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10), Claude Code 2.1.347; S1 and S2 ran on 2.1.346) settled: the Claude permission outcomes and their signals (events table `PermissionAsked`, `PermissionResolved`, `TurnEnded`, `ToolFailed`; WU-7's call-less denial and LATE-3's no-tombstone rule, D40), AskUserQuestion as a permission request (WU-5, events table `NeedsInput`), the Notification lag and keystroke deferral (WU-14), the approval gap (WU-8) and the turn-end cancellations (WU-9). Not run in S3 and moved to [#25](https://github.com/SofianeToumert/swarmalade/issues/25): MCP elicitation as a `NeedsInput` source (WU-5) and denial at a subagent's dialog (WU-7, events table `TurnEnded` and `PermissionResolved`); no rule is pending on S3.

S4 ([#11](https://github.com/SofianeToumert/swarmalade/issues/11), Claude Code 2.1.347, macOS 27.2.1, tmux 3.6a in herdr) settled: SRC-6 (registry status mapping, `shell`, D41), PROC-5 (`revivedAt`, D43; copied meta scope), PROC-7 and RET-5 (meta `stoppedByUser: true` as an end signal, D44), PROC-9 (registry ownership, D42), the registry crash note. A `SessionEnd` from one of two live processes naming the same root and three D42 demotion edges are to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22). The `--bg` subagent kinds are to confirm in [#26](https://github.com/SofianeToumert/swarmalade/issues/26).

S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12), Claude Code 2.1.348, codex-cli 0.177.4 and, after an unplanned upgrade during the spike, 0.178.0 for the sync permission runs, one sync sequence and the second Codex benchmark batch; macOS 27.2.1) settled: LATE-1 (window unchanged: 0 capture-ts inversions in 377 sync and 266 async Pre/Post pairs), the hook execution mode and the capture `ts` point (D45), the `PermissionAsked` timing note (events table). Both agents wait for a sync hook; the per-hook cost of a minimal no-op sync hook is within the fixed bounds, for Codex `PreToolUse` only after a user decision to rerun and pool (D45); both agents cancel unfinished async hooks at teardown, and Codex loses queued ones. The Codex hook mapping the S5 cases assume is to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52). Ordering fixtures: `crates/adapters/tests/fixtures/{claude,codex}/ordering/`.

S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348, macOS 27.2.1; decision rules DR-BG, DR-WAIT, DR-ID, DR-SCOPE and DR-BGID fixed before the runs) settled: background Bash and the shell lifetime (D46: DR-BG supports ending the call at launch or move, with J1 indeterminate in the fixtures), so DER-3 and WA-4 count no shell; explicit waits (WA-1, D46: no documented built-in Claude explicit-wait tool in the configurations examined); task ids and scope (JOIN-3: every value decimal, DR-ID 183 of 183; fresh lists start at `1`, resumed sessions and sessions sharing a list continue its numbering, DR-SCOPE), task facts (D47: JOIN-1, JOIN-4, RET-6, D35, D38, events table `TaskCreated`, `TaskCompleted`); and the background snapshot (D48: events table `ToolStarted`, `ToolEnded`, `TurnEnded`), whose ids are kept under DR-BGID's kept branch (privacy.md CLH-16, PD39). The decision rules ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)): **DR-BG**, a background or moved Bash call ends at launch when a liveness sample taken after its `PostToolUse` identifies the command alive before its end marker (supporting), is contradicted when the command had ended before the Post, and is otherwise indeterminate; **DR-WAIT**, a tool is an explicit wait only when a call of it, exercised, stayed active waiting for its target to finish, each candidate getting one disposition (unavailable, excluded by documented semantics, exercised nonblocking or blocking, inconclusive); **DR-ID**, CLH-4's task-id form stands when every value at the task-id paths (privacy.md CLH-4) is 1 to 10 ASCII digits; **DR-SCOPE**, JOIN-3's session scoping is necessary when two sessions each produce task `1`; **DR-BGID**, the Bash background id is kept as structural only on supporting provenance evidence (one shape, no user text, distinct ids for identical input, one id across the response, the `Stop` entry and the output file name), otherwise the counts-only fallback applies (privacy.md CLH-16, PD39).

S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14), codex-cli 0.178.0, macOS 27.2; multi-agent V2 on `gpt-6-luna` for the full matrix, V1 on `gpt-5.6-luna` for a subset; decision rules DR-PARENT, DR-JOIN, DR-RESULT, DR-LIVE, DR-LATE-RESULT, DR-EDGE, DR-SPAWN, DR-CXWAIT, DR-SHELL, DR-TRUST and DR-OWN fixed before the runs) settled: the Codex hook join (D49: events table, JOIN-1; the #52 hazard), the parent and call link (D50: REL-2, REL-6, events table `RelationshipObserved`), spawn mode (D51), the result-returned event for V2 (D52: PROC-8, events table `ResultReturned`), the wait tools (D53: WA-1, WA-6), edge visibility and closure (SRC-6, RET-5, PROC-7) and host ownership (D54: PROC-9). The decision rules: **DR-PARENT**, a candidate passes only if present for every child and naming its spawner (from the spawner's own spawn record), tree level kept apart from provider depth; **DR-JOIN**, node identity for every hook with `agent_id`, call identity for tool hooks against the child's own history after `subagent_history_start_ordinal`, lifecycle hooks by their own fields; **DR-RESULT**, child completion, completion notification, result delivery and wait return measured separately, `ResultReturned` mapped to the persisted record that names the child, its recipient and the completed turn once per completion; **DR-LIVE**, the same thread takes a new turn with no new `session_meta` or `threads` row; **DR-LATE-RESULT**, a turn-tagged record ends only a current turn (else a to-confirm row); **DR-EDGE**, first visibility and each status transition of an edge, order-classed against the spawn hooks, the child's `session_meta`, `SubagentStart`, its first hook and its `threads` row; **DR-SPAWN**, background when at least one spawn's return precedes the child's first turn end and none follows it; **DR-CXWAIT**, a tool is an explicit wait when a call stayed active until a wake condition, each condition with its own verdict; **DR-SHELL**, **DR-TRUST** and **DR-OWN** as in privacy.md's S7 note and D54. Overlapping intervals are indeterminate (S4 timing model). V1 result records, Codex `archived`, the real VS Code extension, Linux and newer versions stay to confirm (pending markers). Fixtures: `crates/adapters/tests/fixtures/codex/{nesting,results,waits,edges,hosts}/`. The counts in the events table's S7 notes (`RelationshipObserved`, `ResultReturned`), SRC-6, PROC-7's and PROC-8's Codex notes, D49 to D54 and privacy.md CXH-3 are S7 capture totals; the committed fixtures are a subset of those runs (32 children, 32 edges).

S8 ([#15](https://github.com/SofianeToumert/swarmalade/issues/15), SQLite 3.55.0 through rusqlite 0.44.0 `bundled`, macOS 27.2.1 arm64; decision rules DR-READ, DR-FOOTPRINT, DR-REOPEN, DR-CKPT, DR-MAP, DR-IMMUTABLE and DR-LIFETIME fixed before the runs) settled: SRC-5's error mapping, the backoff and the connection lifetime (D55), with the read-only access rules in privacy.md (RO-1, RO-2, RO-7, PD44). The design principle: a scenario's expected generation, committed rows and preconditions come from its design, never from SQLite's output, which is only compared against them; every test database carries a synthetic generation id, so identical rows cannot hide a swap, and every precondition is asserted, so a failed experiment cannot become a passing fixture. The decision rules: **DR-READ**, each read is `current`, `pinned` (the snapshot expected at the start of a read transaction opened before later commits), `stale` (an older state committed at that path), `foreign` (anything else) or `err`; **DR-FOOTPRINT**, before/after snapshots measure creation, deletion, replacement, length class and mode of the database, its sidecars and its directory. Source inspection adds in-place writes, transient truncation of an unlocked writable `-shm` to 3 bytes and regrowth (s4, s4b), and the database SHARED lock retained from successful WAL initialization through close (b1 opens before encountering `BUSY` at prepare); **DR-REOPEN**, a kept connection checks the path's (dev, inode) before each read (changed: reopen; missing: `Unavailable(db_missing)`; recreated: open the new database; same: keep while the last poll succeeded, a kept connection being discarded after any failed poll as D55 states; the fixtures' `kept` instances apply only the identity check), and passes when a kept connection without the check reads `stale` in every quiescent replacement while the policy reads `current`, the check reporting `same` everywhere else; **DR-CKPT**, each checkpoint mode's result, WAL length and next read for a reader in a transaction, an idle reader and none; **DR-MAP**, each reader failure maps to exactly one reason from (code, extended code, phase, path present), and a `db_other` must be explained; **DR-IMMUTABLE**, `immutable=1` on a copy ignores its WAL; **DR-LIFETIME**, a connection per poll unless its median cost exceeds 5 ms or 20 times a kept poll's, a kept connection being eligible only if DR-REOPEN passes. All passed. Fixtures: `crates/adapters/tests/fixtures/sqlite/` (behaviour table in its README). Linux and a kill during a checkpoint stay to confirm in [#53](https://github.com/SofianeToumert/swarmalade/issues/53) (pending markers); the OpenCode journal mode is to confirm in [#57](https://github.com/SofianeToumert/swarmalade/issues/57) (privacy.md pending markers).

S10 ([#16](https://github.com/SofianeToumert/swarmalade/issues/16): herdr sidebar, events hook, socket, focus) settles no state rule.

## Decisions

Decisions taken where the design in epic [#1](https://github.com/SofianeToumert/swarmalade/issues/1) is silent,
cited as `Dn` in the rules above. Like rule IDs, they are never renumbered.

| ID | Decision | Rules |
|---|---|---|
| D1 | Ranks for events outside the fixed tie precedence of [#20](https://github.com/SofianeToumert/swarmalade/issues/20) (epic [#1](https://github.com/SofianeToumert/swarmalade/issues/1)) | ORD-2 |
| D2 | `Unavailable` sources change no state | SRC-5 |
| D3 | Derivation order: `WaitingUser` over `WaitingAgent` over `Working` | DER-1 |
| D4 | `state_since` resets only on a variant change | DER-2 |
| D5 | Ending a turn ends its foreground calls (for Claude, effective background flag `false`, D39) | DER-3 |
| D6 | A permission request with no candidate call is certain and call-less | WU-4 |
| D7 | Retired: superseded by D17 | |
| D8 | A later `blocked` clears the WU-13 uncertain mark | WU-13 |
| D9 | `TurnStarted` after the end revives for every provider | PROC-5 |
| D10 | Post-exit events reconnect a `Disconnected` node | PROC-6 |
| D11 | Non-process ends map to `Done(Finished)` | PROC-7 |
| D12 | Dropped nodes come back, same key, through any state-bearing event (push or activity observation); discovery-only rows never bring them back | RET-4 |
| D13 | Order key `(ts, kind_rank, src_rank, segment, offset)` (user decision) | ORD-1 |
| D14 | An `Uncertain` request keeps its candidate set (user decision) | WU-3, WU-8, WU-11 |
| D15 | Inferred `WaitingAgent` stays, but only qualifying children (non-background or unknown spawn mode) trigger it; known background children never make the parent `WaitingAgent`: the parent is `Working` while its turn is open and `Idle{n}` once it ends. [#6](https://github.com/SofianeToumert/swarmalade/issues/6)'s "only" covers `inferred: false` (user decision) | WA-3, WA-4, WA-5 |
| D16 | An explicit `PermissionResolved(C)` for a candidate resolves the `Uncertain` request | WU-7 |
| D17 | Screen-only requests versus provider requests, and the 15 s timer start | WU-6, WU-13 |
| D18 | Time-driven changes take their deadline instant as timestamp | DER-2 |
| D19 | Entering `Done` clears activity facts; revival starts empty | DER-4 |
| D20 | Ended pull records never create or recreate nodes | RET-5 |
| D21 | Pid-based joins need a unique match; a host owning several root sessions is `Assumed` | JOIN-2, PROC-9 |
| D22 | Closed relationships stay eligible and still count | REL-5 |
| D23 | Which child `on` names | WA-6 |
| D24 | Incremental fold equals a full refold | ORD-7 |
| D25 | Turn scoping and the untagged fallback | LATE-5, WU-9, DER-3 |
| D26 | Deciding source first; stale push facts suspended once another source first decides after the push deadline, whenever that happens; push keeps deciding with no fallback | SRC-2, SRC-3, TR-23 |
| D27 | `ResultReturned` ends the child's open turn | PROC-8 |
| D28 | The Codex closed-edge `Done` is a derived condition | PROC-7 |
| D29 | An unknown-spawn-mode child qualifies for the inferred wait unless the parent started, in the current turn, a background delegation not yet linked to a child; while one exists (started in the current turn and not yet linked, ended or not), unknown-mode children do not qualify (user decision). A Claude delegation counts as such a background delegation while its effective background flag (D39) is `true` | WA-3, WA-5, REL-6, TR-7, TR-8 |
| D30 | Deadlines are fold steps placed in ORD-1 order; the step's instant is the record's `ts`, or `now` after the last record; a record at the deadline instant still sees it unpassed | ORD-8, SRC-2, PROC-4, RET-2, RET-3 |
| D31 | Discovery-only pull records never create or recreate a node; they only annotate nodes already in the model. A push state-bearing event creates a never-seen node; after a drop any state-bearing event recreates it | RET-4, RET-5, RET-6, TR-1, TR-3, TR-10 |
| D32 | The Codex closed-edge `Done` needs a known owning process that has exited and no live owner left; a reconnect clears the exited-owner fact; an `Exact` owner's exit gives `Done(Exited)` first | PROC-7, PROC-6, TR-15, TR-20 |
| D33 | An event tagged with an unseen turn starts that turn if it opens something, and only closes what it names otherwise; the implicit start counts as a new turn starting for WU-6, WU-9 and PROC-5 | LATE-4, WU-6, WU-9, PROC-5 |
| D34 | A new turn (including LATE-4's implicit start) also cancels requests not tagged with an open turn (screen requests, call-less requests raised with no open turn) | WU-9, WU-6, WU-4 |
| D35 | State-bearing events are push events (WU-14's Notification and Claude task records, D47, excluded) and activity observations, plus `ProcessExited` where PROC rules name it; discovery-only, relationship and metadata-only rows are not, so they never reconnect a `Disconnected` node | DER-1, TR-18, TR-20, PROC-4, PROC-6 |
| D36 | Codex `open` edges are relationship facts: they never create a node on their own while no state-bearing event exists for it | RET-5, SRC-6, TR-1 |
| D37 | Claude parentage is derived from current evidence (REL-7). Each LATE-2 incarnation has separate claims, origins, links and background evidence. Ambiguity removes correlation and the call link. Disagreement also removes the exact parent candidate. Reject all cyclic edges and their links together before ranking, with REL-2 fallback when no parent remains. Delegation records outlive their call and keep the incarnation's start flag and effective background flag (D39); a record of unknown origin lasts until the root session of its scope is dropped, or until a drop leaves no node of its scope (user decision) | REL-7, REL-1, REL-5, REL-6 |
| D38 | A Claude record flagged `agent_id_invalid` (including a missing required ID) never joins an agent or directly changes its facts (JOIN-1, JOIN-4). A flagged `TaskCreated` or `TaskCompleted` applies to the task fact `task:<task_id>` by D47 only (S6, [#13](https://github.com/SofianeToumert/swarmalade/issues/13): teammate and subagent task events are flagged; a teammate's implicit completion fires `TaskCompleted` once per turn end with the task file left `in_progress`). A flagged end leaves no tombstone (LATE-1). A flagged delegation contributes unknown-origin evidence for correlation only, never background-flag evidence (D39). REL-7 and DER-1 may consequently change derived waits while agent lifecycle, calls and requests remain untouched | JOIN-4, JOIN-1, REL-7 |
| D39 | A Claude delegation's background flag starts as the explicit `run_in_background` of its earliest unflagged `ToolStarted` that carries the field, or foreground when none does; end records never supply it. The first valid unflagged end record's `launched` code overrides it from that record on: launched means background, completed means foreground, and an error changes nothing. Flagged records (JOIN-4) are never flag evidence. An absent field is never read as background on its own (S2, [#9](https://github.com/SofianeToumert/swarmalade/issues/9), user decision) | REL-6, REL-7, WA-2, WA-3, WA-5, TR-7, TR-8, DER-3, JOIN-4 |
| D40 | Claude abort and denial signals (S3, [#10](https://github.com/SofianeToumert/swarmalade/issues/10), user decisions). An `Interrupt` maps to `TurnEnded{how: Aborted}`. With no open turn an untagged `Interrupt` changes neither calls nor requests (LATE-5, WU-7, WU-9). With `reason: permission_denied` it also maps to a call-less `PermissionResolved{Denied}`, which resolves only a unique eligible request (WU-7). Ambiguous and call-less requests tagged with the ending turn are left to WU-9 (Cancelled), since a turn-ending denial does not show which request was denied. `PermissionDenied` (docs-sourced, not observed) maps to `PermissionResolved{C, Denied}` and `ToolFailed{C, permission_denied}`; ORD-2 applies the resolution first (rank 5 before rank 7). Fold outcomes stay `Approved`, `Denied`, `Cancelled` and `Unknown` (WU-8); `auto_denied` is the source of a denial, not an outcome (privacy.md CAP-5). Installing `Interrupt` and `PermissionDenied` is [#28](https://github.com/SofianeToumert/swarmalade/issues/28); the mapping is [#25](https://github.com/SofianeToumert/swarmalade/issues/25). Limitation: a subagent's `PermissionDenied` and `PostToolUseFailure` carry its `agent_id`, which privacy.md CLH-1 flags (it keeps `agent_id` only on `SubagentStart`, `SubagentStop`, `PreToolUse`, `PostToolUse` and `PermissionRequest`), so under JOIN-4 they change no call or request: the subagent's denied or failed call and its request stay outstanding until a rule that needs no call id ends them, such as its `SubagentStop` (`SessionEnded`, WU-10). Neither event was observed from a subagent (the hooks docs say a subagent's events carry its `agent_id`), so CLH-1 is not extended for them (to confirm in [#25](https://github.com/SofianeToumert/swarmalade/issues/25)) | WU-7, WU-9, LATE-3, ORD-2, JOIN-4, events table |
| D41 | The Claude registry `shell` status maps to working (S4, [#11](https://github.com/SofianeToumert/swarmalade/issues/11), Claude Code 2.1.347). It was seen only while a `run_in_background` Bash command ran after the root's `Stop` (the turn had ended and the prompt was free); a foreground Bash call and a user `!` command both showed `busy`, never `shell`. So `shell` marks a tool run, not a user shell command, and the user's rule for that case is working. Push, while it decides, derives `Idle` for the same moment (a background call is not working, DER-1 row 7), so the registry reads busier than push only after the push deadline (SRC-2). `waiting` (a dialog is open) gives no observation, like any other value | SRC-6, SRC-2, DER-1 |
| D42 | Claude registry files (S4, [#11](https://github.com/SofianeToumert/swarmalade/issues/11)). A file is live only while its `pid` is alive and the process's start time, as an FLD-2 token, equals its `procStart` byte for byte (privacy.md PD37); otherwise it is stale and gives no observation, no ownership and no join. Claude Code's own startup sweep checks only pid liveness, so a file with a live pid and another `procStart` survives it and must be rejected here. A live file gives `Exact` ownership of the session its `sessionId` names now and of that session's subagents of the kinds S4 observed in-process (general-purpose background and foreground subagents: one claude process throughout); other kinds stay `Assumed`. After a session id switch in the same file (`/clear`, an in-session `/resume`), the new id is the owned root from that observation on and the old root loses its `Exact` owner. A root that more than one live file names (a `--resume` of a running session writes a second file for the same id) is `Assumed` for every claiming process; when only one live file names it again (the other file is deleted or stale), that file's process is its `Exact` owner again from that observation on. A file's `delete`, or the file going stale, only stops that file counting as a claimant for certainty (`Exact` against `Assumed`); it ends no ownership. The process keeps the owner record its file gave until its own `ProcessExited` matches it by pid and `procStart` (PROC-1, PROC-3). Demotion (user decision): while a live file of another process names a root, every other process's owner record for that root and its in-process subagents whose file is no longer live (deleted or stale) is `Assumed`, from the first observation where both hold, and it never becomes `Exact` again; its exit then leaves the root and those subagents alone, because an `Exact` owner remains (PROC-2 applies only to nodes owned by no process with `Exact` certainty). This covers a second file written while the first is still live (after either file's `delete` the other file's process is the `Exact` owner and the deleting process keeps an `Assumed` record) and a file written after the first one was deleted or went stale (`kill -9` or `/exit`, then `claude --resume`): the first process's `ProcessExited`, even when the process scan reports it after the new process's `SessionStart`, does not end the new run. One file and no other process's live file: the process stays the `Exact` owner of the root and its in-process subagents after the `delete`, so its exit still ends them `Done(Exited)`; every observed exit but `kill -9` deletes the file before `SessionEnd` and before the process ends, and a background subagent left running by `/exit` gets no other end signal (S4 O23, meta fixture `revive-resume`). A `SessionEnd` from one of two such processes names only the root, not the process (the outcome is to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22)). Three demotion edges are also to confirm in [#22](https://github.com/SofianeToumert/swarmalade/issues/22) (pending markers): several resumers, where a demoted process's late exit finds only `Assumed` owners and gives `Disconnected`; a `kill -9` of one of two live processes, whose outcome depends on whether its exit or its file's staleness is seen first; and a background subagent that died with a crashed process, which stays live under the new process's `Exact` ownership until that process exits when the new process's live file is seen before the crashed process's `ProcessExited` (otherwise PROC-1 ends it `Done(Exited)` through the crashed process's `Exact` record). `--bg` sessions: two concurrent roots had their own pids and files, so each root's own file gives it the same rule; their subagents are to confirm in [#26](https://github.com/SofianeToumert/swarmalade/issues/26) | PROC-9, PROC-1, PROC-3, SRC-6, RET-4 |
| D43 | Claude meta `revivedAt` (S4, [#11](https://github.com/SofianeToumert/swarmalade/issues/11), Claude Code 2.1.347). It is written when the user types a message straight to a finished or user-stopped (D44) subagent in its own view, in the rewrite that drops `finished` for the revived run; at the next `SubagentStop` the rewrite sets `finished: true` and keeps it. A SendMessage revival drops `finished` without writing `revivedAt`, and resume and fork write none. Rule: a meta row revives a `Done` subagent node under the same `NodeKey` (PROC-5, DER-4) when its `revivedAt` is later than the node's `Done` `state_since` and neither its `finished` nor its `stoppedByUser` is `true`. The node remembers the `revivedAt` it applied: the same or an older value never revives again, and a value equal to or older than the `Done` `state_since` does nothing. A row with `finished: true` or `stoppedByUser: true` never revives, whatever its `revivedAt` (it ends the node by PROC-7 if it is live, D44). A revival is a state variant change, so `state_since` becomes the row's `ts` (DER-2); the hide and drop deadlines (RET-2, RET-3) run from the next `Done` `state_since`. DER-2's text is unchanged. A row without `finished` and without a newer `revivedAt` revives nothing by itself (the SendMessage path revives through its hook `SubagentStart`, PROC-5) | PROC-5, PROC-7, DER-2, DER-4, RET-2, RET-3 |
| D44 | Claude meta `stoppedByUser` (S4, [#11](https://github.com/SofianeToumert/swarmalade/issues/11), Claude Code 2.1.347, user decision). Stopping a running subagent from its view rewrites the meta with `stoppedByUser: true` and no `finished`, and fires no `SubagentStop`; it is the only end signal on that path. A meta row with `stoppedByUser: true` ends the subagent like `finished`: `Done(Finished)` by PROC-7, `state_since` the row's `ts` (DER-2). RET-5 treats it as a record that shows an ended node: it never creates or recreates a node. A later row with a newer `revivedAt` and neither `finished` nor `stoppedByUser` `true` revives the node by D43 (S4 O25: the revive rewrite sets `stoppedByUser: false`, and the next rewrite removes the key). Privacy keeps the key as a boolean only (privacy.md CLM-1, PD38) | PROC-7, RET-5, D43, DER-2 |
| D45 | Hook execution mode and capture `ts` (S5, [#12](https://github.com/SofianeToumert/swarmalade/issues/12), Claude Code 2.1.348, codex-cli 0.177.4 and 0.178.0, macOS 27.2.1; the decision rule was fixed before the runs; the capture point and the Codex `PreToolUse` rerun are user decisions). **Sync.** swarmalade installs every hook synchronously, with no `async`, for both agents. Positive evidence was required to choose async and none was found. Both agents dispatch the next event of a call only after a sync hook exits. With a 2 s sync `PreToolUse`, the call's `PostToolUse` hook started after the `PreToolUse` hook ended in 15 of 15 calls on each agent: on Claude at least 49 ms later (median about 52 ms; the first call of each run 778 to 2159 ms), on Codex at least 63 ms later (median about 69 ms, max 191.8 ms). Codex started a sync `PermissionRequest` hook 39 to 40 ms after the sync `PreToolUse` ended. **Cost.** Added latency of a minimal no-op hook in INST-8 form (`{ /usr/bin/true; } >/dev/null 2>&1; exit 0`) against no hook, paired by round and call, first call dropped, nearest-rank: Claude `PreToolUse` p50 10.0 ms and p95 115.0 ms, `PostToolUse` 15.5 and 107.9 ms (n = 57 each, stream tool_use to tool_result); Codex `PreToolUse` 7.9 and 128.6 ms (n = 114, two batches pooled, see below), `PostToolUse` 10.3 and 74.6 ms (n = 57; boundaries from the Codex trace and `--json`, because `--json` reports a command only after its `PreToolUse` hooks and completes it before its `PostToolUse` hooks). The bounds, 50 ms at p50 and 150 ms at p95, apply per hook: both hooks on one Claude call add 37.6 and 176.2 ms (Codex 8.0 and 46.6 ms), so the p95 of a call with both hooks exceeds the per-hook bound, and the rule does not cover it. Codex `PreToolUse` did not meet the bound under the pre-fixed rule: batch 1 (B0 and B1, 3 rounds, 0.177.4) gave 12.0 and 317.4 ms (n = 57), over the p95 bound. The user decided to rerun B0 and B1 for 3 more rounds (batch 2, 0.178.0, 7.3 and 45.9 ms, n = 57) and to judge the pooled 114 pairs, 7.9 and 128.6 ms, which meet the bounds: the pass rests on that user decision, not on the pre-fixed rule alone. The batch-1 `PreToolUse` boundary was noisy at this scale: in the same batch, B3 (both hooks installed) measured it shorter than B0 with no hook (median paired difference −12.3 ms, n = 57). **Order.** Under sync hooks the capture `ts` follows causal order under the tested conditions. A wall-clock step (NTP) can still invert two stamps; ORD-1 then still gives a deterministic result, and LATE-1 covers an end stamped before its start. SHIM-2 (privacy.md) bounds only the stdin read, not the shim's run; "never block" rests on the shim's own work being short and non-blocking (privacy.md SHIM-3), which [#24](https://github.com/SofianeToumert/swarmalade/issues/24) keeps. **Capture `ts`.** The shim stamps the envelope `ts` (privacy.md CAP-3) from the wall clock at process start, before reading stdin ([#18](https://github.com/SofianeToumert/swarmalade/issues/18), [#24](https://github.com/SofianeToumert/swarmalade/issues/24)); ORD-1 sorts by it. **Async, not used.** Claude: `"async": true` (and `"asyncRewake": true`) on a `type: "command"` hook, ignored on `Interrupt`; the docs say "Async hooks can't block or control Claude's behavior", "Once an async hook is running in the background, Claude Code doesn't enforce `timeout` on it", and with `-p` "Claude Code kills any async hook still running at teardown and finalizes it with outcome `cancelled`". Codex: `async = true` on a command hook (accepted on `PreToolUse`, S5); at most eight background hooks run at once per session, the rest wait, and shutdown aborts them; `SessionEnd` always runs synchronously. **Delivery limitation of async hooks**, whatever a run shows: both agents cancel unfinished async hooks at teardown. S5 saw it: an async `Stop` never wrote a record (Claude and Codex, 3 of 3 each); an async final `PostToolUse` was cancelled (Claude 3 of 3, Codex 1 of 3); with twelve parallel Codex calls whose async hooks slept 3 s, eight `PreToolUse` hooks started and were cancelled and the other four and all twelve `PostToolUse` hooks never started. **Async hazard.** An async `PreToolUse` and the sync `PermissionRequest` for the same call are dispatched together: Claude stamped the request 6.9 to 10.2 ms after the `PreToolUse` (3 of 3), and Codex once 0.006 ms before it (0.177.4, 1 run). A request for call A that sorts before A's start has three outcomes. With no other active same-name call on the node that has no request yet, it has no candidate (WU-2), is call-less (WU-4), may be resolved by no unrelated call (WU-11) and is cancelled when the turn ends (WU-9). With exactly one other active same-name call B that has no request yet, WU-2 correlates it to B, and B's `PostToolUse` resolves it as Approved (WU-8) while A may still wait at its dialog; WU-11 cannot prevent this, because B is the request's own call. With two or more such calls, WU-3 makes the request `Uncertain` with that candidate set, and it resolves when they have all ended (WU-3, WU-8), again by calls other than A while A may still wait. This mis-correlation is a further hazard of async; async is rejected because no positive evidence was found for it (Sync above). No correlation rule changes (user decision): re-correlating within a window W would bind call A's call-less request to a call B that starts on the same node within W, and B's `PostToolUse` would resolve A's request as approved, which WU-11 forbids; no W establishes identity. Other S5 facts: hooks matching one event run in parallel and the call waits for the slowest (both); sync `PreToolUse` hooks of parallel calls run concurrently (both); a hook that reaches its `timeout` is killed and the agent continues (both); a sync `SessionEnd` hook within its budget (Claude 1.5 s, Codex 1 s default) is delivered and one over it is killed; no payload of either agent carries a timestamp or sequence field | ORD-1, LATE-1, CAP-3 |
| D46 | Claude background Bash and waits (S6, [#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348, macOS 27.2.1; the decision rules were fixed before the runs). **Representation.** A `run_in_background` Bash call ends at launch. S6 originally reported 39 of 39 launches supporting DR-BG across `-p`, interactive and `claude --bg` sessions (root and subagent launches), with `PostToolUse` 0.1 to 1.1 s after `PreToolUse`. The checked-in subset has 15 marked launches (14 supporting, 1 indeterminate, 0 contradictory) and 2 supporting moved calls. In J1, `mk:1` was already alive before `SessionStart`, with no intervening `gone`. The post-hook sample cannot identify the launched process. This leaves J1 indeterminate without changing DR-BGID. The historical totals include runs outside the fixtures. A foreground call moved to the background ends at the move the same way: by timeout (`BASH_DEFAULT_TIMEOUT_MS`, Post about 5.1 s after the Pre, with `timedOutAfterMs`) and by `Ctrl+B` (Post 1.0 to 1.3 s after the key, with `backgroundedByUser`), S6 originally reported 6 of 6 supporting (3 each). So the shell is not a call, not a child node and not a task fact; DER-3 needs no change (nothing of it is active at the turn end) and WA-4 counts no shell. The Post's `backgroundTaskId` is the provider's id for the shell, kept as `bg_task` (privacy.md CLH-16 (a), D48). **Lifetime** (end markers and process liveness, independent of the hooks): after `Stop` the shell keeps running and the prompt is free; when it ends, a notification turn runs (`UserPromptSubmit`, `Stop`), also in `-p`, which waits after the result before `SessionEnd`. If the turn is still running then, the notification's `UserPromptSubmit` comes with no `Stop` before it (S6 W1 headless, W1i interactive, B1m headless). In W1 and W1i (6 of 6 runs) that `UserPromptSubmit` carried the running turn's `prompt_id`; in B1m (3 of 3) two back-to-back `UserPromptSubmit`s with no `Stop` between them carried different ones. While privacy.md CLH-2 drops `prompt_id`, the notification's `UserPromptSubmit` is an untagged `TurnStarted`, so LATE-5 ends the first turn and starts an anonymous one. If [#25](https://github.com/SofianeToumert/swarmalade/issues/25) keeps `prompt_id` as the turn id, the W1 case becomes a `TurnStarted` for the current turn, which LATE-5 leaves unchanged (one turn continues), while B1m's still ends the first turn. A shell started by a foreground subagent is stopped when that subagent ends (the subagent's `SubagentStop` still lists it running; no hook fires at its death). `TaskStop` and the `/tasks` view stop it with no hook at its death and no notification turn; `TaskStop`'s own call lasts about 0.1 s. `/exit` with a shell running asks for confirmation, then kills the shell just before `SessionEnd` (`reason: prompt_input_exit`); the output file is kept. The registry shows `shell` while it runs after `Stop` (D41). **Explicit waits** (DR-WAIT, privacy.md CLH-11). No documented built-in tool is an explicit wait on 2.1.348 in the configurations examined: `TaskOutput` (removed in v2.1.277) and `WaitForMcpServers` are unavailable; `ScheduleWakeup` is excluded by its documented semantics ("Reschedules the next iteration of a self-paced `/loop`"). `Monitor` returned while the producer was still running. `Workflow` returned `async_launched` before the shell's end marker. `SendMessage` returned `success: false` before `SubagentStop`. Of 13 `ListAgents` polls, 12 finished before `SubagentStop` and the last began after it. `TaskStop` cancelled the shell, which was already gone before its `PostToolUse`. Asked to wait, the model ran one foreground Bash poll, a `Working` call (DER-1 row 7), or ended its turn and resumed in the notification turn. **Monitor.** Its `PreToolUse` and `PostToolUse` both fire under matcher `*`; the call ends at once and the watch shows as a `monitor` entry of `Stop.background_tasks` (D48 counts it) | WA-1, WA-4, DER-3, D41, D48 |
| D47 | Claude task facts (S6, [#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348, user decision). A task fact is display-only, keyed `task:<task_id>` in the root `session_id` scope (JOIN-3), with the value `open` or `completed`. `TaskCreated` makes the key `open` and `TaskCompleted` makes it `completed`. Task records are neither push events nor state-bearing (Terms, D35); they join no node (JOIN-1) and create or recreate none (RET-6); they never change a node's state, `state_since`, `last_event_at` or push deadline, and are never children (WA-4). **Precedence:** `completed` is sticky. A `TaskCompleted` for a key makes it `completed` whatever the order of `ts` or of delivery; a `TaskCreated` with a later `ts` never reopens it, and a repeated `TaskCompleted` changes nothing. So the fact is the same under ORD-1 sorting of any `ts` order (timestamp inversion) and any delivery order (ORD-5). A task reopened in storage fires no hook (S6 T1: `TaskUpdate` to `pending` succeeded, rewrote the file and fired nothing) and stays `completed` here; completing it again fires `TaskCompleted` again, which changes nothing. **Flagged records** (JOIN-4) apply to the key only, with no owner or agent taken. **Retention:** task facts belong to the scope, not to a node, so DER-4 (entering `Done`, revival) never clears them. They are dropped with the scope's root node at RET-3. A scope with task facts but no node keeps them until 24 h after the scope's latest task record (an ORD-8 deadline, like RET-3), then drops them. A dropped root that is recreated (RET-4) does not get the dropped facts back. The shared-list edge (`CLAUDE_CODE_TASK_LIST_ID`, team lists: a completion keyed by a session that never created the task) is to confirm in [#63](https://github.com/SofianeToumert/swarmalade/issues/63) | JOIN-1, JOIN-3, JOIN-4, RET-6, WA-4, ORD-8, D35, D38, events table |
| D48 | Claude background-work facts (S6, [#13](https://github.com/SofianeToumert/swarmalade/issues/13), Claude Code 2.1.348, user decisions; privacy.md CLH-16, PD39). Display-only facts on the call record and the root node; they change no state: WA-4's `bg_children` still counts only child nodes, the registry `shell` (D41) stays the only activity signal of a running shell, and the enclosing `ToolEnded` and `TurnEnded` stay state-bearing. A flagged record (JOIN-4) carries none of them: the shim keeps no `bg_task` on a flagged Bash `PostToolUse` and derives nothing from a flagged `Stop` (privacy.md CLH-16), and a reader drops them on any record but an unflagged Bash `PostToolUse` or root `Stop` (privacy.md CAP-7). `SubagentStop`'s `background_tasks` stays dropped. **Launch records.** A Bash `ToolEnded` with `bg_task` creates a launch record; the call itself still ends there (D46), as D37 already does for delegation records that outlive their call. Key: root scope, `CallId` and the LATE-2 incarnation; the record holds `bg_task` and a mark, first **launched**. A `ToolEnded` with `bg_task` whose `PreToolUse` was never seen still creates the record; a `PreToolUse` with no `ToolEnded` creates none. A repeated `ToolEnded` for the same key changes nothing; a different `bg_task` for the same key is ambiguous: the record keeps the first and the TUI shows no mark. Launch records are scope facts, not activity, so DER-4 and revival leave them; they go when the scope's root is dropped (RET-3), or when a drop leaves no node of its scope, as D37's unknown-origin records do, and a recreated root (RET-4) does not get them back. At most 64 per scope: past that, the oldest finished record goes first, then the oldest record. **Snapshot.** Each root `Stop` gives one snapshot of the session's background work. It is **complete** only when `background_tasks` is an array, every entry is an object whose `type` is a string in the closed set and whose `status` is a string in the observed status set (privacy.md FLD-8), every running `shell` entry's id passes CLH-16's pattern, no id repeats, the running shell ids fit `bg_shells`' cap, and every per-type count is at most 10 000; otherwise it is **partial**. An absent `background_tasks` key (registry unreachable, per the docs) or a non-array value gives **no snapshot**. **`bg_counts`:** per closed type (`shell`, `subagent`, `monitor`, `workflow`, `teammate`, `cloud_session`, `mcp_task`, and `other` for an unlisted type), the number of entries with a running status, each 0 to 10 000 (past that, the type's count is dropped and the snapshot is partial); a partial snapshot still counts its valid entries and is marked `partial`. **`bg_shells`:** the set of running shell ids that pass the pattern, at most 32 (32 ids of 9 bytes, quoted and comma-separated, are under 400 bytes); more than 32 makes the snapshot partial and the set is omitted, never truncated. Whole-line sizing against [#23](https://github.com/SofianeToumert/swarmalade/issues/23)'s 4 KiB line is [#18](https://github.com/SofianeToumert/swarmalade/issues/18)'s and #23's. **Marks.** A launched call whose `bg_task` is in a complete or partial snapshot's `bg_shells` is marked **running**. It is marked **finished** only when a later **complete** snapshot omits it, or when the root's own `SessionEnded` (from `SessionEnd`) applies. A `SessionEnded` from `SubagentStop` changes no launch record and no count (S6 B4: a subagent's shell stopped with the subagent while the root's facts stayed). A root `SessionEnd` while another live process still owns the root (registry fixture `resume-running`) follows [#22](https://github.com/SofianeToumert/swarmalade/issues/22)'s outcome for that edge (PROC-7, PROC-9, D42); D48 adds no rule of its own. A partial snapshot, no snapshot, a flagged `Stop` or an unknown status never marks a shell finished. A `bg_shells` id with no matching launch only counts. **Replacement.** The latest snapshot replaces the counts; no snapshot keeps the previous counts; the root's end clears them | events table (`ToolEnded`, `TurnEnded`), WA-4, D41, D46, DER-1 |
| D49 | Codex node identity and hook join (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), codex-cli 0.178.0, rule DR-JOIN fixed before the runs). A Codex hook with `agent_id` joins the sub-agent node whose thread id it is (720 of 720 hooks); `session_id` names the root reached by following that descendant's parent chain (720 of 720) and scopes the join (JOIN-1). Tool hooks match the node's own history: `tool_use_id` is an item or call id of that thread at or after `subagent_history_start_ordinal` (514 of 514; none failed), never of another thread's history; `turn_id` is the node's own turn. `SubagentStart` carries the child's first own turn (78 of 78) and `SubagentStop` the child's `agent_transcript_path`. Ids: V2 multi-agent calls are direct (`call_…`), V1 multi-agent calls and every code-mode command go through code mode (`exec-<uuid>`, the item id). | events table, JOIN-1, LATE-4, LATE-5 |
| D50 | Codex parent and call link (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), rule DR-PARENT). A child's parent is `session_meta.source.subagent.thread_spawn.parent_thread_id`, `Exact`; `session_meta.parent_thread_id`, the `threads.source` parent and the edge row's `parent_thread_id` name the same spawner (78 of 78 children: V1 27, V2 51; tree level 2: 11). No kept hook field does: `SubagentStart.session_id` names the root, wrong at level 2 (11 of 11). `SubagentStop.transcript_path` ends in the spawner's thread id (62 of 78 children; the other 16 had no `SubagentStop`), but it is a path, dropped under privacy.md CXH-1, and arrives too late to attach the child at spawn. Each observed `SubagentStop` in the fixtures is the last hook of its own completed turn. The same child can run again, as in `results/r1-v2`, where two distinct turns each have a `SubagentStop`. These counts are S7 capture totals; the committed fixtures are a subset (32 children: V1 9, V2 23; tree level 2: 5; `SubagentStop` in 27, none in 5). Provider depth equalled tree level in every child (root 0) and still never picks a parent (REL-4). The call link is the spawner's spawn record whose id is the spawn call's `tool_use_id`: V2 `SubAgentActivity` `kind: started` (`agent_thread_id`), V1 `CollabAgentToolCall` `spawn_agent` (`receiver_thread_ids`). | REL-2, REL-4, REL-6, events table |
| D51 | Codex spawn mode (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), rule DR-SPAWN). A Codex spawn is background: the spawn call's `PostToolUse` ended before the child's first turn end in 78 of 78 spawns with a child end (V1 27, V2 51), none after. | REL-6, WA-3, WA-5 |
| D52 | Codex result returned (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), rules DR-RESULT, DR-LIVE, DR-LATE-RESULT). For V2, `ResultReturned{child, parent, turn}` is the `SubAgentActivity` `kind: completed` item (`subagent-completed-<turn>`) persisted in the recipient's rollout, once per completed child turn (44 of 44; aborted turns have none); `parent` is the initiator of that child turn (3 of 44 differ from the tree parent, all R4) and `turn` the completed turn. The result text (`agent_message` to the tree parent, no turn id) and the wait's return are not the event. It ends `turn` only while `turn` is the child's current turn; an earlier `turn` closes nothing current (LATE-4); a record without `turn` follows LATE-5. No observed record landed after the child's next turn started; the Synthetic `r5-synthetic` case shows the rule. After a return the child takes its next turn on the same thread (9 two-turn children: no new `session_meta`, no new `threads` row, `archived` 0). V1 has no turn-tagged record: to confirm in [#54](https://github.com/SofianeToumert/swarmalade/issues/54). | PROC-8, LATE-4, LATE-5, events table |
| D53 | Codex explicit waits (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), rule DR-CXWAIT, U13, U16). V2 `wait_agent` (hooks: `collaborationwait_agent`) and V1 `multi_agent_v1wait_agent` are explicit waits (WA-1). Observed wakes: a child completion (V2 33, V1 23), the timeout (V2 8, V1 3: at `timeout_ms`, within 1.5 s), and an immediate return when a completion was already pending (V2 6, V1 14). A V1 wait with several targets returned at the first target's completion (`nesting/n1-v1`). In the fixtures a blocking completion requires the entire child completion poll strictly between the pre-hook end and post-hook start. Overlap leaves wake timing indeterminate even when the returned receiver is known (`waits/w-v1`). V2 associates a child turn by the waiter's own completion notification in rollout order, leaving the association open when the evidence is ambiguous. User input typed into the CLI during a V2 wait returned it at once, far short of its `timeout_ms` (W2 fixture: about 6 s of 120 s), its `PostToolUse` ending before the input's `UserPromptSubmit` starts (3 of 3 W2 runs; the input then steers the same turn); V1 was not tried. `on` (WA-6): V2 has no target, so it is absent; V1 names the sole live target and is absent while two or more are live. | WA-1, WA-6 |
| D54 | Codex ownership (S7, [#14](https://github.com/SofianeToumert/swarmalade/issues/14), rule DR-OWN). The owner of a Codex hook is the nearest ancestor in the `codex` role: the chain was hook command ← account shell ← `codex` in every run with hooks (103 of 103: `exec`, the CLI and the app-server). `Exact` for an `exec` or CLI process that hosts one root and its sub-agents: every hook of that root and its sub-agents resolved to one (pid, start time) and no sub-agent had a process of its own. The S7 host fixtures compare claims per root from the first hook to the first `gone` for the same (pid, start time). H4 records both exits. H1 combines two sequential exec runs without exit sightings, so `SessionEnd` bounds each capture there but does not establish process exit. A resume in a new process (`codex exec resume`, or `codex resume` after the first exits) is a new owner, told apart by start time. The 0.178.0 CLI refuses to resume a root another live process holds ("open in another app", every attempt, 4 recorded), so no concurrent claim was observed; one would be `Assumed` (D42 analogue). A CLI process after `/new` (two roots) and the app-server (two threads at once) are `Assumed` (D21). The real VS Code extension and Linux are to confirm in [#62](https://github.com/SofianeToumert/swarmalade/issues/62). | PROC-9 |
| D55 | SQLite `Unavailable`, backoff and connection lifetime (S8, [#15](https://github.com/SofianeToumert/swarmalade/issues/15), rules DR-MAP, DR-REOPEN, DR-LIFETIME). A reader failure maps to one reason, the first matching row winning: (1) `CANTOPEN` with the path absent → `db_missing`; (2) `CANTOPEN` → `db_cantopen`; (3) `BUSY` or `LOCKED`, any extended code → `db_busy`; (4) `READONLY`, any extended code → `db_readonly`; (5) `CORRUPT` → `db_corrupt`; (6) `NOTADB` → `db_notadb`; (7) `SCHEMA` at any phase, or `ERROR` at prepare → `schema_mismatch`; (8) `IOERR` (any extended code), `PROTOCOL` or `NOMEM` → `db_io`; (9) anything else, `ERROR` at step and non-SQLite rusqlite errors included → `db_other`. The inputs are the primary and extended codes, the phase (`open`, `prepare`, `step`) and whether the path exists (a `stat` just before the operation). rusqlite's `SqliteFailure` and prepare-time `SqlInputError` are read for their codes only; their strings are never bound (privacy.md ERR-2, RO-7). Observed on SQLite 3.55.0: rows 1 to 7 and 9. Row 9 arose in one scenario (fixture `schema/k2-drop-selected-column`). The kept reader recorded two `db_other` failures at seq 8 and 10 because automatic re-prepare of a statement cached before the column drop failed at `step`. A per-poll connection prepares afresh and gets row 7. Row 8 was not elicited. After an `Unavailable` poll the source retries at 1, 2, 4 and 8 s, then every 10 s; the first successful poll resets the schedule; delays come from the injected `Clock`. The BUSY, LOCKED and CANTOPEN rows hold for extended codes S8 did not elicit. Each poll opens a new connection (`mode=ro` URI, `busy_timeout(Duration::ZERO)`: `SQLITE_BUSY` returns at once, SQLite's own bounded internal retries aside), runs one short read transaction and closes it: no read transaction is held across polls, since one blocks the writer's TRUNCATE checkpoint (fixture `checkpoint/c5-read-txn-pins-wal`). DR-LIFETIME: a fresh poll's median was 356.3 µs (p95 458.1 µs), 1.81 times a kept poll's 196.5 µs (p95 307.3 µs), under both the 5 ms and the 20× thresholds. The unoptimized test ran 1000 polls per strategy on the same 500-row database with the same idle writer, closing the kept reader before timing fresh polls. A kept connection, should a later decision adopt one, applies DR-REOPEN before each read: (dev, inode) changed → discard and open the path anew; path missing → discard and report `Unavailable(db_missing)`; path recreated → open the new database; same → keep while healthy. Healthy means the connection's last poll succeeded: a kept connection is discarded after any failed poll, since a failure can persist on it (fixture `schema/k2-drop-selected-column`: a kept cached statement fails with `db_other` until the connection is discarded). A database renamed over a path whose old WAL still holds committed frames reads the old generation even after a reopen (fixture `replace/r2-rename-swap-stale-sidecars`, adversarial): no reader policy corrects it. | SRC-5, SRC-6, RET-5 |

Last updated: 2026-12-19, issue [#15](https://github.com/SofianeToumert/swarmalade/issues/15).
