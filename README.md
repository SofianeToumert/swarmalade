# swarmalade

A live terminal dashboard for every AI coding agent on your machine.

swarmalade shows all your running agents in one place: sessions, subagents,
background agents and background tasks, grouped by project and parent. Each
one carries its state (working, waiting on you, waiting on another agent,
idle, done), and an animated graph shows how the agents interact: spawns,
returned results and messages travel along the edges as particles. Agents
that need you are pinned at the top.

It is agent-agnostic: each agent kind is one adapter plus synthetic fixtures,
so adding a new agent is a small, self-contained contribution.

## Status

**Early development.** Nothing is usable yet. The repository currently holds
the workspace scaffold; the roadmap lives in the project's GitHub issues.

## Planned support matrix

| Agent | Live state | Subagents / children | Interactions | Status |
|---|---|---|---|---|
| Claude Code | hooks + session registry | yes | spawns, returns, messages | planned (MVP) |
| Codex | hooks + local state db + rollouts | yes | spawns, returns | planned (MVP) |
| OpenCode 1.2+ | plugin events + local db | yes | spawns, returns | planned (MVP) |
| herdr | screen state, sidebar rollup, plugin panes | n/a | n/a | planned (MVP) |
| Gemini, Grok, Kimi, Pi | | | | later |

Any other agent process is shown through a process scan, with less detail.

## Design principles

- **One binary, no daemon.** A tiny hook shim appends events to a local log;
  the dashboard rebuilds state from that log plus read-only reads of each
  agent's own local state.
- **Explicit hooks only.** Hooks are installed only by
  `swarmalade hooks install`, which shows a diff, asks, keeps a backup and
  only appends. Uninstall is supported.
- **Private by default.** Everything stays on your machine. The log holds
  short agent-written summaries, kept 7 days while swarmalade runs and
  pruned by whole day; it never keeps prompts or prompt-derived titles, and
  `hooks uninstall` offers to delete it. See
  [docs/privacy.md](docs/privacy.md).
- **Fun but clear.** Motion can be full, reduced or off; `NO_COLOR` and an
  ASCII mode are supported, and colour is never the only signal.

## Building from source

```sh
cargo build --release
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md), and
[docs/adding-an-adapter.md](docs/adding-an-adapter.md) to add an agent.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.
