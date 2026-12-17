# Claude ordering fixture: async-append-inversion

**Observed.** Hand-built synthetic stand-in for spike S5 ([#12](https://github.com/SofianeToumert/swarmalade/issues/12)) scenario C3 on Claude Code 2.1.348, macOS 27.2.1. The step order, key layout, JSON types, closed-set values and timing classes follow what S5 recorded; every value is synthetic.

Hook configuration (S5 instrument, shown with a synthetic command):

```json
{
 "hooks": {
  "SessionStart": [
   {
    "hooks": [
     {
      "type": "command",
      "command": "demo:{ /home/dev/bin/s5log SessionStart sync 0 none; } >/dev/null 2>&1; exit 0"
     }
    ]
   }
  ],
  "UserPromptSubmit": [
   {
    "hooks": [
     {
      "type": "command",
      "command": "demo:{ /home/dev/bin/s5log UserPromptSubmit sync 0 none; } >/dev/null 2>&1; exit 0"
     }
    ]
   }
  ],
  "Stop": [
   {
    "hooks": [
     {
      "type": "command",
      "command": "demo:{ /home/dev/bin/s5log Stop sync 0 none; } >/dev/null 2>&1; exit 0"
     }
    ]
   }
  ],
  "PreToolUse": [
   {
    "hooks": [
     {
      "type": "command",
      "command": "demo:{ /home/dev/bin/s5log PreToolUse async 2000 after_read; } >/dev/null 2>&1; exit 0",
      "async": true
     }
    ],
    "matcher": "*"
   }
  ],
  "PostToolUse": [
   {
    "hooks": [
     {
      "type": "command",
      "command": "demo:{ /home/dev/bin/s5log PostToolUse async 0 none; } >/dev/null 2>&1; exit 0",
      "async": true
     }
    ],
    "matcher": "*"
   }
  ]
 }
}
```

- `PreToolUse` and `PostToolUse` are `async: true`; `PreToolUse` sleeps 2000 ms after reading stdin. Claude does not wait: the call's `PostToolUse` hook starts about 15 to 25 ms after its `PreToolUse` hook, and appends about 2 s before it. `hooks.jsonl` is in append order, so each call's `PostToolUse` line comes before its `PreToolUse` line, while the capture stamps (`start` steps) keep causal order. S5 C3: 57 pairs, 57 append inversions, 0 capture-ts inversions; in every run the last call's async `PreToolUse` was cancelled at teardown (start without end).
- `timeline.jsonl`: one line per observed hook step, in clock order: `seq`, `dt_ms` (since launch), `source` (`hook`), `op` (`start`: the hook process started and stamped its capture time, before reading stdin; `read`: stdin read; `append`: the log line was written; `end`: the process exited), `hook_line` (1-based line of `hooks.jsonl`, `null` for a record that never arrived), `mode` (`sync` or `async`), `slept_ms` (the instrument's deliberate sleep before that step) and `pid` (synthetic). A record's capture `ts` is its `start` step (`docs/states.md` D45); `hooks.jsonl` is in `append` order.
- Reconstruction rule (`demo:` encoding): every hook free-text value (`prompt`, `last_assistant_message`, `transcript_path`, every `tool_input` and `tool_response` string) is `demo:` text, as in the S3 and S4 fixtures; closed-set values (`hook_event_name`, `tool_name`, `permission_mode`, `source`, SessionEnd `reason`, `agent_type`) are written as recorded. Object keys earlier fixtures alias stay aliased: `effort` holds `demo_key`; `context_window` (new in 2.1.348, `{context_window_size: number}`) is aliased the same way.
- Leak token: the plain string `demo-leak-prompt` is not in any record; tests that serialize the fold or the log use it as a stand-in prompt and assert it never appears (`docs/privacy.md` NEVER-1, CAP-1).
- Ids are fake and continue the S1 to S4 sequences (sessions from `...8000-000000000056`, prompts from `...9000-00000000007f`, tool ids from `toolu_test118`, agents from `a000000000000d048`); pids are synthetic, from 43127. Paths sit under `/home/dev/`.
- ORD-1 result: `PreToolUse` sorts before `PostToolUse` by capture `ts` for both calls; a live fold that sees the late `PreToolUse` after the `PostToolUse` rewinds (ORD-7) and ends with the same model: each call opens and ends normally, no tombstone.
- Source: S5 C3
