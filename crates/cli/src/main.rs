//! swarmalade: a live terminal dashboard for every AI coding agent on your machine.
//!
//! Early development: no commands are implemented yet.

const USAGE: &str = "swarmalade: a live terminal dashboard for AI coding agents

Early development: no commands are implemented yet.

Usage: swarmalade [--version | --help]";

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V") => println!("swarmalade {}", env!("CARGO_PKG_VERSION")),
        _ => println!("{USAGE}"),
    }
}
