# Claude subagent fixtures

Hand-written synthetic stand-ins built from the payload and meta shapes that
spike S1 ([#8](https://github.com/SofianeToumert/swarmalade/issues/8))
recorded. They hold no captured value.

- Scenarios: `fg` (one foreground delegation), `siblings` (two delegations in
  one turn), `nested` (delegations from inside subagents, spawn depth 2 and
  deeper), `bg` (a background delegation). Each has `hooks.jsonl`, one hook
  payload per line, and `subagents/agent-<id>.meta.json` files.
- Ids are fake: session, agent and tool-use ids come from fixed fake
  sequences and name no real session.
- The `prompt_id` values are placeholders. S1 recorded only whether the field
  was present, so these values encode no observed per-prompt behaviour.
- `demo_unknown` and the `demo_key` entry inside `effort` stand in for
  undocumented keys that S1 saw; capture tests use them to check that the
  closed allowlist drops unknown keys.
- Free text uses `demo:` values and paths sit under `/home/dev/`.
