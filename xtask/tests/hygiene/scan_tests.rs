//! Tests of the file scan and of the path, email, token and extra-pattern checks.

use crate::support::{assert_scan, relative_scanned, scratch_repo, scratch_repo_with};
use crate::{
    extra_patterns, has_email, has_real_linux_home, has_token, repo_root, scan_repo, scanned_files,
    violations,
};

#[test]
fn hyg_3_shipped_files_contain_no_personal_or_secret_data() {
    let root = repo_root();
    let files = scanned_files(&root);
    assert!(
        files.iter().any(|f| f.ends_with("README.md")),
        "the scan must include README.md"
    );
    let failures = scan_repo(&root, &extra_patterns());
    assert!(
        failures.is_empty(),
        "hygiene violations:\n  {}",
        failures.join("\n  ")
    );
}

#[test]
fn hyg_2_flags_home_paths_and_account_fields() {
    assert!(!violations("see /Users/someone/project", &[]).is_empty());
    assert!(!violations(r#"{"creator_user_id": 1}"#, &[]).is_empty());
    assert!(violations("/home/dev/project", &[]).is_empty());
}

#[test]
fn hyg_2_flags_emails_but_not_mentions() {
    assert!(has_email("write to someone@example.org today"));
    assert!(!has_email("CLAUDE.md contains @AGENTS.md"));
    assert!(!has_email("pin actions/checkout@v7"));
}

#[test]
fn hyg_2_flags_token_prefixes_at_word_starts() {
    assert!(has_token("key: sk-abc123", "sk-", None));
    assert!(!has_token("a task-list item", "sk-", None));
    assert!(has_token("ghp_abcdef", "ghp_", None));
    assert!(has_token("toolu_01abc", "toolu_", Some("test")));
    assert!(!has_token("toolu_test01", "toolu_", Some("test")));
}

#[test]
fn hyg_5_extra_patterns_match_case_insensitively() {
    let extra = vec!["SomeAccount".to_string()];
    assert!(!violations("owned by someaccount", &extra).is_empty());
    assert!(violations("owned by nobody", &extra).is_empty());
}

#[test]
fn hyg_1_scans_nested_fixtures_and_scenarios_at_any_depth() {
    let root = scratch_repo(
        "hygiene_nested_dirs",
        &[
            "README.md",
            "crates/store/tests/fixtures/log.jsonl",
            "crates/adapters/tests/fixtures/claude/pre_tool_use.json",
            "crates/viz/scenarios/fanout.toml",
            "crates/core/src/fixtures/not_scanned.json",
            "target/tests/fixtures/skipped.json",
        ],
    );
    let files: Vec<String> = scanned_files(&root)
        .iter()
        .map(|f| f.strip_prefix(&root).unwrap().display().to_string())
        .collect();
    for expected in [
        "crates/store/tests/fixtures/log.jsonl",
        "crates/adapters/tests/fixtures/claude/pre_tool_use.json",
        "crates/viz/scenarios/fanout.toml",
    ] {
        assert!(
            files.iter().any(|f| f == expected),
            "{expected} not scanned: {files:?}"
        );
    }
    assert!(!files.iter().any(|f| f.contains("not_scanned")));
    assert!(!files.iter().any(|f| f.starts_with("target")));
}

#[test]
fn hyg_2_flags_home_paths_of_any_user_but_dev() {
    assert!(!violations("cwd is /home/alice/project", &[]).is_empty());
    assert!(!violations(r#"{"cwd": "/home/dev2/x"}"#, &[]).is_empty());
    assert!(!violations("see /home/alice", &[]).is_empty());
    assert!(violations("cwd is /home/dev/project", &[]).is_empty());
    assert!(violations("paths look like `/home/dev/...`", &[]).is_empty());
    assert!(violations("written as `/home/<user>/`", &[]).is_empty());
}

#[test]
fn hyg_1_skipped_dirs_are_never_entered_inside_scanned_dirs() {
    let root = scratch_repo(
        "hygiene_skipped_in_walk",
        &[
            "README.md",
            "docs/kept.md",
            "docs/target/skipped.md",
            "docs/node_modules/pkg/skipped.md",
            "examples/.git/skipped",
            "crates/viz/scenarios/node_modules/skipped.toml",
        ],
    );
    let files = relative_scanned(&root);
    assert!(files.iter().any(|f| f == "docs/kept.md"), "{files:?}");
    assert!(
        !files.iter().any(|f| f.contains("skipped")),
        "skipped dirs entered: {files:?}"
    );
}

#[cfg(unix)]
#[test]
fn hyg_1_symlinks_are_never_followed() {
    use std::os::unix::fs::symlink;
    let root = scratch_repo(
        "hygiene_symlinks",
        &["README.md", "docs/kept.md", "crates/core/src/lib.rs"],
    );
    let outside = scratch_repo(
        "hygiene_symlinks_outside",
        &["leak.md", "tests/fixtures/leak.json"],
    );
    symlink(&outside, root.join("docs/linked_dir")).expect("symlink dir");
    symlink(outside.join("leak.md"), root.join("docs/linked_file.md")).expect("symlink file");
    symlink(&outside, root.join("crates/core/linked")).expect("symlink nested");
    symlink(outside.join("leak.md"), root.join("LINKED.md")).expect("symlink root file");
    let files = relative_scanned(&root);
    assert!(files.iter().any(|f| f == "docs/kept.md"), "{files:?}");
    assert!(
        !files.iter().any(|f| f.contains("link")),
        "symlink followed: {files:?}"
    );
}

#[test]
fn hyg_1_non_utf8_text_is_scanned_and_only_binary_extensions_are_skipped() {
    let mut latin1 = b"caf\xe9 notes from /Users/someone/project".to_vec();
    latin1.push(b'\n');
    let root = scratch_repo_with(
        "hygiene_bytes",
        &[
            ("README.md", b"demo: synthetic"),
            ("docs/latin1.txt", &latin1),
            ("docs/logo.svg", b"<svg><!-- /Users/someone --></svg>"),
            ("docs/shot.png", b"\x89PNG /Users/someone"),
            ("docs/anim.GIF", b"GIF89a /Users/someone"),
        ],
    );
    let failures = scan_repo(&root, &[]);
    for flagged in ["docs/latin1.txt", "docs/logo.svg"] {
        assert!(
            failures.iter().any(|f| f.starts_with(flagged)),
            "{flagged} not scanned: {failures:?}"
        );
    }
    for skipped in ["docs/shot.png", "docs/anim.GIF"] {
        assert!(
            !failures.iter().any(|f| f.starts_with(skipped)),
            "{skipped} scanned: {failures:?}"
        );
    }
}

#[test]
fn hyg_2_home_user_is_the_whole_segment() {
    for leak in [
        "cwd is /home/émile/project",
        "see /home/dev/../alice/notes",
        "see /home/dev2",
        "see `/home/alice`",
        "/home/dev.alice/x",
    ] {
        assert!(has_real_linux_home(leak), "{leak} passed");
    }
    for ok in [
        "cwd is /home/dev.",
        "paths look like /home/dev...",
        "under `/home/dev`, always",
        "a placeholder `/home/<user>/`",
        r#"{"cwd": "/home/dev/project"}"#,
        "the bare prefix `/home/`",
    ] {
        assert!(!has_real_linux_home(ok), "{ok} flagged");
    }
}

#[test]
fn hyg_2_flags_windows_home_paths() {
    assert!(!violations(r"cwd C:\Users\someone\x", &[]).is_empty());
    assert!(!violations(r#"{"cwd": "C:\\Users\\someone"}"#, &[]).is_empty());
    assert!(!violations(r"c:\users\someone", &[]).is_empty());
}

#[test]
fn hyg_2_flags_github_token_prefixes() {
    for token in [
        "github_pat_11abc",
        "gho_abc123",
        "ghu_abc123",
        "ghs_abc123",
        "ghr_abc123",
        "ghp_abc123",
    ] {
        assert!(
            !violations(&format!("token {token}"), &[]).is_empty(),
            "{token} passed"
        );
    }
    assert!(violations("the ghost_writer flag", &[]).is_empty());
}

#[test]
fn hyg_2_home_user_skips_empty_and_dot_segments() {
    for leak in [
        "see /home//alice/x",
        "see /home/./alice",
        "/home/.//./alice",
    ] {
        assert!(has_real_linux_home(leak), "{leak} passed");
    }
    for ok in ["see /home//dev/x", "see /home/./dev/x"] {
        assert!(!has_real_linux_home(ok), "{ok} flagged");
    }
}

#[cfg(unix)]
#[test]
fn hyg_1_scanned_dirs_are_not_reached_through_symlinked_components() {
    use std::os::unix::fs::symlink;
    let root = scratch_repo("hygiene_symlinked_component", &["README.md"]);
    let outside = scratch_repo(
        "hygiene_symlinked_component_outside",
        &["fixtures/leak.json", "x/fixtures/leak.json"],
    );
    symlink(&outside, root.join("tests")).expect("symlink tests");
    let files = relative_scanned(&root);
    assert!(
        !files.iter().any(|f| f.contains("leak")),
        "symlinked component followed: {files:?}"
    );
}

#[test]
fn hyg_1_databases_and_archives_fail_the_scan() {
    assert_scan(
        "hygiene_magic",
        &[
            ("README.md", b"demo: synthetic"),
            ("docs/state.db", b"SQLite format 3\0rest"),
            ("docs/shot.png", b"SQLite format 3\0rest"),
            ("crates/a/tests/fixtures/log.jsonl.gz", b"\x1f\x8b\x08\0"),
            ("crates/a/scenarios/s.zst", b"\x28\xb5\x2f\xfdxx"),
            ("examples/bundle.zip", b"PK\x03\x04xx"),
            ("docs/plain.txt", b"demo: plain text"),
        ],
        &[
            "docs/state.db",
            "docs/shot.png",
            "crates/a/tests/fixtures/log.jsonl.gz",
            "crates/a/scenarios/s.zst",
            "examples/bundle.zip",
        ],
        &["docs/plain.txt"],
    );
}
