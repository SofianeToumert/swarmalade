# Codex hook trust vectors (S7)

Spike S7 ([#14](https://github.com/SofianeToumert/swarmalade/issues/14)), codex-cli 0.178.0, rule DR-TRUST, `docs/privacy.md` INST-10. Tests: `crates/install/tests/trust.rs`.

## Algorithm (source: `rust-v0.178.0`)

Codex keeps one `[hooks.state."<key>"]` table per handler, with `trusted_hash` set when the user trusts it.

- **Key** (`codex-rs/hooks/src/lib.rs`, `hook_key`): `<key source>:<event label>:<group index>:<handler index>`. For a user config the key source is the config file's path; the label is the event's snake-case name (`session_start`, `pre_tool_use`, ...); the indexes are the 0-based positions of the `[[hooks.<Event>]]` group and of the handler within its `hooks` array.
- **Hash** (`codex-rs/hooks/src/engine/discovery.rs`, `NormalizedHookIdentity`; `codex-rs/config/src/fingerprint.rs`, `version_for_toml`): the identity `{event_name, matcher (if the event takes one and the group sets it), hooks: [normalized handler]}`; the normalized handler is `type`, `command`, `timeout` (600 when unset; `SessionEnd` and `Interrupt` 1 when unset, clamped to 1..=3), `async` (false when unset), and `statusMessage`, `onFailure`, `includeWorkspaceRoots` (only when true) and `additionalContextLimit` (only when not 2500) when set. It is converted to JSON, every object's keys sorted, serialized compact, then SHA-256, written `sha256:` and lowercase hex.

So the key depends on the position and the path, the hash on the handler's content only.

## Vectors

Each `<tv>/config.toml` is the vector's hook table with `demo:` commands (it never runs); `expected.json` is swarmalade's own handler's entry:

- `key`: rebuilt with the synthetic source `/home/dev/.codex/config.toml` (`key_provenance: synthetic`): the real key embeds the scratch path, which never ships.
- `canonical_json`, `digest`: the identity and hash computed from the TOML. `digest_provenance: observed` means Codex 0.178.0 wrote exactly this `trusted_hash` for the byte-identical table in the S7 scratch config after approval in the TUI; `derived` means computed only.

| Vector | What | Expected |
|---|---|---|
| `tv1` | one `SessionStart` handler | baseline |
| `tv2` | a `PreToolUse` group with `matcher = "Bash"` | the matcher is hashed |
| `tv3` | `timeout = 30` | the timeout is hashed |
| `tv4` | a foreign group inserted before ours | key `:1:0`, hash as `tv1` |
| `tv5` | a foreign handler before ours in the same group | key `:0:1`, hash as `tv1` |
| `tv6` | our command edited | key as `tv1`, hash changes |

## Verdicts (DR-TRUST)

Each vector was written into the scratch config in the order tv3, tv2, tv1, tv4, tv1, tv5, tv1, tv6 (keeping `[hooks.state]`), and approved with "Trust all" in the TUI's startup review. Codex's `trusted_hash` equalled our digest for every handler of every vector (6 of 6 of ours, 8 of 8 in all), with the key prefix exactly the config path as given. So the algorithm reproduces, and every `digest` here is `observed`.

What Codex asked to review at each step (the startup review's "N hooks are new or changed"):

- `tv4` after `tv1`: 2. The foreign handler now sits at our old key `:0:0` with a different hash (modified), and ours is at the new key `:1:0` (new): a position shift makes our entry untrusted again although its hash is unchanged.
- `tv5` after `tv1`: 2, the same way (`:0:0` modified, ours new at `:0:1`).
- `tv1` after `tv4` or `tv5`: 1 (`:0:0` modified back to ours).
- `tv6` after `tv1`: 1 (same key, new hash: modified).
- `tv2` after `tv3`, `tv1` after `tv2`: 1 each.

```facts
trust: tv1 observed
trust: tv2 observed
trust: tv3 observed
trust: tv4 observed review:2
trust: tv5 observed review:2
trust: tv6 observed review:1
```
