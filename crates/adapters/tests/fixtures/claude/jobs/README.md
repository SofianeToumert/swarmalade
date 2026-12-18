# Claude background-session (jobs) fixtures (spike S6)

Synthetic stand-ins for spike S6 ([#13](https://github.com/SofianeToumert/swarmalade/issues/13)) run J1 on
Claude Code 2.1.348, macOS 27.2.1: one `claude --bg` session.

- `bg-session` (J1): hooks, timeline and the job and daemon file layouts (`storage/`, key layout only, every
  value synthetic), each at the checkpoint its README names: `state.json` as last written before `claude rm`,
  `roster.json` after `SessionEnd`.

swarmalade reads none of these files (privacy.md CLX-1): `jobs/<job id>/state.json` carries an environment map
with a session credential, and `daemon/control.key` and `daemon/auth/` hold secrets; the watcher never opened the
last two. The spike's watcher parsed `jobs/<id>/state.json` in memory for key shapes, closed-set values and keyed id digests only; no free-text or credential value kept.
Rules: privacy.md CLX-1, CLR-3; states.md D46.
