# Claude AskUserQuestion fixtures

Hand-built synthetic stand-ins for spike S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) on Claude Code 2.1.347: the AskUserQuestion dialog answered and dismissed. They hold no captured value.

- `answer` (S3 Q1): AskUserQuestion: `PreToolUse` > `PermissionRequest` (`tool_name` `AskUserQuestion`) > `Notification` `permission_prompt` > `PostToolUse` after the user answers.
- `esc` (S3 Q2): AskUserQuestion dismissed with Esc: `Interrupt` (`user`, `permission_denied`, `terminal`), no `PostToolUse`, no `Stop`.

Ids are fake and continue the S1 and S2 sequences; free text uses `demo:` values and paths sit under `/home/dev/`.
