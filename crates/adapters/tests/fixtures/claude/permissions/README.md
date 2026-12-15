# Claude permission fixtures

Hand-built synthetic stand-ins for spike S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) on Claude Code 2.1.347: what each user action at a permission dialog fires, in recorded order. They hold no captured value. Each scenario directory has `hooks.jsonl` and a README with the scenario, the `demo:` reconstruction rule and the leak tokens.

- `approve` (S3 A1): A Bash call prompts; the user picks option 1 (Yes) 1.5 s after the dialog, before the 6 s notification: `PreToolUse` > `PermissionRequest` (no `tool_use_id`) > `PostToolUse` > `Stop`, and no `Notification`.
- `approve-notified` (S3 A1s): As `approve`, but the user waits for the `permission_prompt` `Notification` (about 6 s after `PermissionRequest`) before picking Yes.
- `approve-always` (S3 A2): The user picks option 2 (the dialog's "Yes, and always allow" option); a second identical call in the next turn fires `PermissionRequest` and prompts again, and is approved with Yes.
- `deny` (S3 D1): The user picks option 4 (No): `Interrupt` with `source` `user`, `reason` `permission_denied`, `via` `terminal`; no `PostToolUse`, no `PostToolUseFailure`, no `Stop`.
- `deny-notified` (S3 D1s): As `deny`, after the `permission_prompt` `Notification`.
- `deny-feedback` (S3 D2): The user highlights No, presses Tab and submits feedback text: no `Interrupt`; the denied call gets no `PostToolUse` or `PostToolUseFailure`; the model makes a new call (a new `PreToolUse`, blocked by a `PreToolUse` hook here) and the turn ends with `Stop`. The feedback text is in no hook payload.
- `esc` (S3 C1): The user presses Esc at the dialog: `Interrupt` (`user`, `permission_denied`, `terminal`), no `Stop`.
- `ctrl-c` (S3 C2): One Ctrl-C at the dialog fires no hook and leaves the dialog open; the `permission_prompt` `Notification` comes about 12 s after `PermissionRequest`; the dialog is then dismissed with Esc (`Interrupt` `permission_denied`).
- `ctrl-c-twice` (S3 C3): Two Ctrl-C at the dialog cancel it like Esc (`Interrupt` `permission_denied`); the session stays open and later exits with `/exit`.
- `exit-at-prompt` (S3 C3k): The terminal closes while the dialog is open: `SessionEnd` with `reason` `other`, and no `Interrupt`, `PostToolUse` or `Stop`.
- `interrupt-running` (S3 R1): The user approves, then presses Esc while the command runs: `Interrupt` with `reason` `stop`; no `PostToolUse`, no `PostToolUseFailure`, no `Stop`.
- `parallel` (S3 M1): Two Bash calls asked in parallel run one after the other: the second `PreToolUse` and `PermissionRequest` come only after the first call's `PostToolUse`; the first is approved, the second denied (`Interrupt` `permission_denied`).
- `failed-command` (S3 F0): An allowed command (no dialog: read-only in manual mode) exits non-zero: `PostToolUseFailure` with `is_interrupt` `false`.
- `subagent` (S3 S1): A foreground subagent's Bash call prompts: `PermissionRequest` carries the subagent's `agent_id` and `agent_type`; approved fast, no `Notification`.
- `subagent-notified` (S3 S1s): As `subagent`, approved after the `permission_prompt` `Notification`, which carries no `agent_id`.
- `background-subagent` (S3 S2b): A background subagent's Bash call prompts after the root `Stop`: `PermissionRequest` with the subagent's `agent_id`, approved; the root turn then gets the task notification (`UserPromptSubmit`, `Stop`).
- `print-auto-deny` (S3 N1): Print mode with `--permission-prompts none`: `PreToolUse` > `PermissionRequest` > `Stop`; the call is denied with no `PermissionDenied`, `PostToolUse` or `PostToolUseFailure`.
- `dont-ask` (S3 N2): Print mode with `--permission-mode dontAsk`: `PreToolUse` > `Stop`; no `PermissionRequest` and no `PermissionDenied`.
- `deny-rule` (S3 N3): Print mode with a matching `--disallowedTools` rule: `PreToolUse` > `Stop`; no `PermissionRequest` and no `PermissionDenied`.

Ids are fake and continue the S1 and S2 sequences; free text uses `demo:` values and paths sit under `/home/dev/`.
