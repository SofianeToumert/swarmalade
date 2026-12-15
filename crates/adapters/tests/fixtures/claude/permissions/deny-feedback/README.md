# Claude permission fixture: deny-feedback

Hand-built synthetic stand-in for one spike S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10))
scenario on Claude Code 2.1.347 (interactive, in tmux; S1 and S2 ran on 2.1.346). The event order, key layout, JSON
types, closed-set values (`hook_event_name`, `permission_mode`, `notification_type`, `Interrupt`
`source`/`reason`/`via`, `SessionEnd` `reason`, `is_interrupt`, `permission_suggestions[].type`) and id
classes follow what S3 recorded; every value is synthetic.

- The user highlights No, presses Tab and submits feedback text: no `Interrupt`; the denied call gets no `PostToolUse` or `PostToolUseFailure`; the model makes a new call (a new `PreToolUse`, blocked by a `PreToolUse` hook here) and the turn ends with `Stop`. The feedback text is in no hook payload.
- `hooks.jsonl`: one hook payload per line, in recorded order.
- Ids are fake: session, prompt, agent and tool-use ids continue the S1 and S2 fixed fake sequences.
- `demo_unknown_2`, `demo_unknown`, `demo_key` and `demo_key_<n>` stand in for undocumented keys S3
  saw at exactly those places; capture tests use them to check that the closed allowlist drops unknown
  keys. As in the S2 fixtures (`docs/privacy.md` CLH-12), the top-level undocumented string key is
  `demo_unknown_2` on every event and the top-level undocumented object is `demo_unknown`; S3 kept
  keyed digests of key names only, so whether they are S2's and S1's keys is not established.
- Reconstruction rule (`demo:` encoding). Written form: inside `tool_input`, `tool_response` and
  `permission_suggestions` (including the `tool_input` of `PermissionRequest` and `PermissionDenied`),
  every string leaf whose key is not structural (`type`, `status`, `id`, `subagent_type`, `agent_type`,
  their camelCase forms such as `agentType` and `toolName`, and keys ending `_id` or `Id`) is written
  `demo:` plus its value; outside them, so is every value of a free-text key (`description`, `prompt`,
  `summary`, `message`, `title`, `error`, `name`, `text`, `content`, `subject`, `transcript_path`,
  `agent_transcript_path`, `last_assistant_message`), and the free-text `reason` of
  `PermissionDenied`. Reading: a test strips exactly one leading `demo:` to recover the synthetic value
  at these keys only, where a fixture has them: `permission_suggestions[].destination`, `.behavior` and
  `.mode` (closed sets: `session`, `acceptEdits`, ...); hook top-level `transcript_path` and
  `agent_transcript_path`. At every other key `demo:` is part of the value: every other free-text value
  (messages, titles, errors, denial reasons, prompts, commands, directories) keeps its `demo:` prefix,
  and a test compares it as written. `SessionEnd` and `Interrupt` `reason`, `Interrupt` `source` and
  `via`, `notification_type` and `permission_mode` are closed-set values, written as recorded without
  `demo:`.
- Leak tests for dropped text (`docs/privacy.md` CLH-5, CLH-6, CLH-7, CLH-15) use the plain tokens, never a
  `demo:` value, and look for them as substrings, not by whole-value equality, in every serialized
  output and log: `demo-leak-message` (a runtime payload holds Notification text at `message`),
  `demo-leak-title` (`title`), `demo-leak-error` (`PostToolUseFailure` `error`), `demo-leak-reason`
  (`PermissionDenied` `reason`), `demo-leak-suggestion` (anywhere inside `permission_suggestions`) and
  `demo-leak-feedback` (deny feedback text; S3 found it in no hook payload). The fixture values embed
  the tokens that apply to this scenario inside their `demo:` strings (`demo-leak-suggestion` here).
- Paths sit under `/home/dev/`.
- Source: S3 scenario D2.
