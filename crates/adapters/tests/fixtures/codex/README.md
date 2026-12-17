# Codex fixtures

Hand-built synthetic Codex hook fixtures. They hold no captured value: free text uses `demo:` values, paths sit under `/home/dev/`, `model` is `demo-model`, and ids are fake, in a Codex series of their own:

- sessions: `00000000-0000-7000-8000-0000000000c1`, then counting up;
- turns: `00000000-0000-7000-9000-0000000000c1`, then counting up;
- sub-agent ids: `00000000-0000-7000-a000-0000000000c1`, then counting up;
- tool ids: `call_demo0001`, then counting up;
- pids: synthetic, from 43127 (shared with the Claude ordering fixtures).

Families:

- `ordering/`: spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)), hook stamp and append order with sync and async hooks.

The Codex hook-to-event mapping these fixtures assume (`UserPromptSubmit` → `TurnStarted{turn_id}`, `PreToolUse`/`PostToolUse` → `ToolStarted`/`ToolEnded` by `tool_use_id`, `Stop` → `TurnEnded{turn_id}`) is to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52).
