# Claude notification fixtures

Hand-built synthetic stand-ins for spike S3 ([#10](https://github.com/SofianeToumert/swarmalade/issues/10)) on Claude Code 2.1.347: `Notification` timing without a keystroke and with one. They hold no captured value.

- `idle` (S3 I1): One turn, then no input: `Notification` `idle_prompt` about 60 s after `Stop`.
- `keystroke-deferral` (S3 L2): A keystroke (Down) 4 s into the dialog moves the `permission_prompt` `Notification` to about 12 s after `PermissionRequest`; then Esc.

Ids are fake and continue the S1 and S2 sequences; free text uses `demo:` values and paths sit under `/home/dev/`.
