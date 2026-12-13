# Contributing to swarmalade

Thanks for your interest. swarmalade is in early development, so expect the
internals to move.

## Workflow

1. Open or pick an issue first, so the change fits the roadmap.
2. Keep each change focused, with its tests in the same change.
3. Run the gates before opening a pull request:

   ```sh
   cargo fmt --all --check
   cargo clippy --all-targets --all-features -- -D warnings
   cargo test --all
   ```

4. New dependencies: add the version to the root `[workspace.dependencies]`
   and see [docs/dependencies.md](docs/dependencies.md).

## Tests

- Tests are deterministic: inject the home directory and the clock, never
  sleep, and never read your real home directory or agent configs.
- Fixtures are synthetic. Free-text values (titles, descriptions, summaries,
  messages, names) start with `demo:`. A captured payload must go through
  `cargo xtask scrub-fixture` before it is committed.
- The hygiene test (`xtask/tests/hygiene.rs`) fails on home paths, email
  addresses, account ids, token prefixes and non-`demo:` free text in shipped
  files. Set `SWARMALADE_HYGIENE_EXTRA` to add your own patterns locally.

## Adding an agent

See [docs/adding-an-adapter.md](docs/adding-an-adapter.md).

## License

By contributing, you agree that your contributions are dual licensed under
MIT OR Apache-2.0, as described in the [README](README.md#license).
