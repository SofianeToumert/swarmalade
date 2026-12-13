//! Repository tooling. Run with `cargo xtask <command>`.

use std::process::ExitCode;

const USAGE: &str = "Usage: cargo xtask <command>

Commands:
  scrub-fixture   Scrub a captured payload into a public-safe fixture (planned, M1)
  gen-fixtures    Regenerate synthetic fixtures (planned, M1)";

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some(cmd @ ("scrub-fixture" | "gen-fixtures")) => {
            eprintln!("xtask {cmd}: not implemented yet");
            ExitCode::FAILURE
        }
        Some("--help" | "-h") | None => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            ExitCode::FAILURE
        }
    }
}
