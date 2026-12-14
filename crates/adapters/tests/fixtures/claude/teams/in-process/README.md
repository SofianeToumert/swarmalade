# Claude agent-teams fixture (in-process teammate)

Hand-built synthetic stand-in for spike S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9))
scenario C2 on Claude Code 2.1.346: an interactive session with `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`
and `--teammate-mode in-process`. The lead spawns one teammate with the Agent tool's `name`
(`demo-worker`); the teammate runs Glob, delegates to one foreground subagent and messages the lead;
the lead creates and completes a task, messages the teammate, and asks it to shut down. Key layout,
JSON types, closed-set values and id classes follow what S2 recorded; every value is synthetic.

- `hooks.jsonl`: one hook payload per line, in recorded order. Teammate events share the lead's
  `session_id` and carry `agent_id` `a<name>-<16 hex>` (here `ademo-worker-00000000000e0001`) and
  `agent_type` equal to the teammate name; neither has the subagent id shape. The teammate's own
  subagent has a subagent-shaped id. The `Agent` call that spawns the teammate ends with
  `status: teammate_spawned`, `agentId` equal to the hook `agent_id`, and `teammate_id`
  `demo-worker@session-00000000`.
- `subagents/agent-<id>.meta.json`: meta files at the end of the run, the teammate's own included
  (`spawnDepth` 0, no `toolUseId`); the teammate's subagent names the teammate in `parentAgentId`.
- `storage/teams/session-00000000/` and `storage/tasks/session-00000000/`: the team and task files at
  the recorded templates (`config.json`, `inboxes/<agent name>.json`, `<task id>.json`, `.lock`,
  `.highwatermark`), each as seen at one checkpoint while the team ran. The team name is `session-`
  plus the first 8 characters of the lead session id. Inbox entries are removed once delivered; the
  team directory is gone after a normal exit and the tasks directory stays.
- Inbox `text` holds a structured message as escaped JSON after `demo:`. In `inboxes/team-lead.json`
  it is written exactly
  `"demo:{\"demo_key\": \"demo: x\", \"from\": \"demo-worker\", \"timestamp\": \"2026-01-01T00:00:00.000Z\", \"type\": \"idle_notification\"}"`;
  strip the one `demo:` to get the JSON.
- Ids are fake and continue S1's fixed sequences. `demo_unknown`, `demo_unknown_<n>`, `demo_key` and
  `demo_key_<n>` stand in for undocumented keys S2 saw at exactly those places. In inbox entries,
  `demo_unknown_inbox` stands in for an undocumented inbox key; it is unrelated to the hook-level
  `demo_unknown_2` (`docs/privacy.md` CLH-12).
- Reconstruction rule (`demo:` encoding). Written form: inside `tool_input` and `tool_response`, every
  string leaf whose key is not structural (`type`, `status`, `id`, `subagent_type`, `agent_type`, their
  camelCase forms such as `agentType`, and keys ending `_id` or `Id`) is written `demo:` plus its
  value; outside them, so is every value of a free-text key (`description`, `prompt`, `summary`,
  `message`, `name`, `text`, `content`, `subject`, `transcript_path`, `agent_transcript_path`,
  `last_assistant_message`). Reading: a test strips exactly one leading `demo:` to recover the
  synthetic value at these keys only, where a fixture has them: SendMessage `tool_input.to` and
  `tool_input.recipient`; Agent `tool_input.name`, `tool_response.name` and `tool_response.team_name`;
  team `config.json` `name` and `members[].name`; subagent meta `name`; inbox `text` when what follows
  `demo:` is a JSON object; hook top-level `transcript_path` and `agent_transcript_path`. So `"to":
  "demo:a000000000000d022"` is the recipient `a000000000000d022`, and `"name": "demo:demo-worker"` is
  `demo-worker`, equal to `teammate_name`, inbox `from` and the local part of `teammate_id`. At every
  other key `demo:` is part of the value: every other free-text value (descriptions, prompts,
  summaries, message bodies, patterns, commands, plain inbox text) keeps its `demo:` prefix, and a test
  compares it as written.
- Leak tests for teammate names (`docs/privacy.md` CLH-9) use the plain token (e.g. `demo-worker`) as
  the marker, never a `demo:` value, and look for it as a substring, not by whole-value equality, in
  every serialized output and log and in every artifact read from meta files: a name can sit inside a
  longer value. A runtime payload holds the name without `demo:` at `agent_type`, `agentType`,
  `agent_id`, `agentId`, `teammate_id`, `teammate_name`, inbox `from`, subagent meta `parentAgentId`,
  in the meta file name (`agent-<id>.meta.json`) and in the inbox file name (`inboxes/<name>.json`);
  after the one `demo:` is stripped, it also holds it at `agent_transcript_path`, SendMessage `to` and
  `recipient`, Agent `name`, teammate meta `name`, the `from` inside inbox `text` JSON and team
  `config.json` `members[].name`. A `demo:` marker would miss those leaks.
- Hook top-level `teammate_name`, `team_name`, inbox `from`, `timestamp` and `read` carry plain
  synthetic tokens.
- Paths sit under `/home/dev/`.
- Source: S2 scenario C2.
