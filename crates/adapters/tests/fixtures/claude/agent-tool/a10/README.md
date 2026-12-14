# Claude Agent tool fixture: absent flag, interactive

Hand-built synthetic stand-in for one spike S2 ([#9](https://github.com/SofianeToumert/swarmalade/issues/9))
scenario on Claude Code 2.1.346 (interactive, tmux). The key layout, JSON types, closed-set values (`status`,
`run_in_background`, `background_tasks[].type`) and id classes follow what S2 recorded; every value is
synthetic.

- One delegation without the flag in an interactive session, launched. Two internal agents fire only `SubagentStop` (no `SubagentStart`), with subagent-shaped ids and an `agent_type` outside the known set (`demo-internal`).
- `hooks.jsonl`: one hook payload per line, in recorded order. `subagents/agent-<id>.meta.json`: the
  subagent meta files at the end of the run.
- Ids are fake: session, prompt, agent and tool-use ids continue S1's fixed fake sequences.
- `demo_unknown`, `demo_unknown_<n>`, `demo_key` and `demo_key_<n>` stand in for undocumented keys S2
  saw at exactly those places; capture tests use them to check that the closed allowlist drops unknown
  keys.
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
- Paths sit under `/home/dev/`.
- Source: S2 scenario A10.
