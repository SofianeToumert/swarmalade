# Codex fixtures

Hand-built synthetic Codex hook fixtures. They hold no captured value: free text uses `demo:` values, paths sit under `/home/dev/`, `model` is `demo-model`, and ids are fake, in a Codex series of their own:

- sessions: `00000000-0000-7000-8000-0000000000c1`, then counting up;
- turns: `00000000-0000-7000-9000-0000000000c1`, then counting up;
- sub-agent ids: `00000000-0000-7000-a000-0000000000c1`, then counting up;
- tool ids: `call_demo0001`, then counting up;
- pids: synthetic, from 43127 (shared with the Claude ordering fixtures).

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)) continues each series: sessions from `...8000-0000000000c8`, turns from `...9000-0000000000ca`, sub-agent threads from `...a000-0000000000c3`, tool ids from `call_demo0020`, pids from 43257. It adds code-mode item ids `exec-00000000-0000-7000-b000-0000000000c1` and up, inter-agent message ids `amsg_00000000-0000-7000-d000-0000000000c1` and up, and `item_demo…` and `req_demo…` labels.

Families:

- `ordering/`: spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)), hook stamp and append order with sync and async hooks.
- `nesting/`, `results/`, `waits/`, `edges/`, `hosts/`: spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)), sub-agent parent signal and hook join, result return, waits, spawn edges, host ownership and the hook shell, on codex-cli 0.178.0 with multi-agent V2 (`gpt-6-luna`) and V1 (`gpt-5.6-luna`). Each family's README gives the timing model.

The Codex hook-to-event mapping these fixtures assume (`UserPromptSubmit` → `TurnStarted{turn_id}`, `PreToolUse`/`PostToolUse` → `ToolStarted`/`ToolEnded` by `tool_use_id`, `Stop` → `TurnEnded{turn_id}`) is to confirm in [#52](https://github.com/SofianeToumert/swarmalade/issues/52).
