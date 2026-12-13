# Adding an agent adapter

> Stub. This guide is completed once the first adapter (Claude) lands.

An agent kind plugs into swarmalade through three pieces, all in
`crates/adapters` and `crates/install`:

- a **hook mapper** that captures an allowlisted subset of the agent's hook
  payload (the privacy boundary) and maps it to semantic events;
- a **pull adapter** that reads the agent's own local state read-only, for
  discovery, relationships and state the hooks miss;
- an **installer** that adds and removes swarmalade's hook entries losslessly.

## Checklist

- [ ] Mapper and capture allowlist, with leak tests for each privacy mode
- [ ] Synthetic fixtures (free text starts with `demo:`)
- [ ] Pull adapter (read-only)
- [ ] Installer with byte-level golden tests
- [ ] Theme entry (glyph and colour)
- [ ] Support matrix row in the README
- [ ] A line in a demo scenario
- [ ] Privacy review: a source field table (with its Locations line) for the
  new agent in [docs/privacy.md](privacy.md), and no prompt-derived titles or
  names persisted
