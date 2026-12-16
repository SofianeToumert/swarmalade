//! Shared test helpers: scratch repos and scan assertions.

use crate::fields::free_text_leaks;
use crate::lex::Syntax;
use crate::{scan_repo, scanned_files};
use std::fs;
use std::path::{Path, PathBuf};

/// Builds a scratch repo under Cargo's per-target temp dir (never the real home).
pub(crate) fn scratch_repo(name: &str, files: &[&str]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("scratch file has a parent"))
            .expect("create scratch dir");
        fs::write(&path, "demo: synthetic").expect("write scratch file");
    }
    root
}

/// Builds a scratch repo whose files hold the given bytes.
pub(crate) fn scratch_repo_with(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for (file, bytes) in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().expect("scratch file has a parent"))
            .expect("create scratch dir");
        fs::write(&path, bytes).expect("write scratch file");
    }
    root
}

pub(crate) fn relative_scanned(root: &Path) -> Vec<String> {
    scanned_files(root)
        .iter()
        .map(|f| f.strip_prefix(root).unwrap().display().to_string())
        .collect()
}

/// Asserts which scratch files `scan_repo` flags and which it leaves clean.
pub(crate) fn assert_scan(name: &str, files: &[(&str, &[u8])], flagged: &[&str], clean: &[&str]) {
    let root = scratch_repo_with(name, files);
    let failures = scan_repo(&root, &[]);
    for f in flagged {
        assert!(
            failures.iter().any(|v| v.starts_with(&format!("{f}:"))),
            "{f} not flagged: {failures:?}"
        );
    }
    for f in clean {
        assert!(
            !failures.iter().any(|v| v.starts_with(&format!("{f}:"))),
            "{f} flagged: {failures:?}"
        );
    }
}

/// Asserts that each body leaks (and each `ok` body passes) in `.snap` files,
/// behind an insta header, and in `.yaml` fixtures.
pub(crate) fn assert_yaml_bodies(name: &str, leaks: &[&str], oks: &[&str]) {
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let (mut flagged, mut clean) = (Vec::new(), Vec::new());
    for (kind, bodies, out) in [("leak", leaks, &mut flagged), ("ok", oks, &mut clean)] {
        for (i, body) in bodies.iter().enumerate() {
            let snap = format!("crates/tui/tests/snapshots/{kind}{i}.snap");
            let yaml = format!("crates/a/tests/fixtures/{kind}{i}.yaml");
            files.push((
                snap.clone(),
                format!("---\nsource: x\n---\n{body}").into_bytes(),
            ));
            files.push((yaml.clone(), body.as_bytes().to_vec()));
            out.extend([snap, yaml]);
        }
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan(name, &files, &flagged, &clean);
}

/// A ratatui `Buffer` `Debug` snapshot, as `Buffer::fmt` prints it.
pub(crate) fn ratatui_buffer(width: u16, rows: &[&str]) -> String {
    let mut s = format!(
        "---\nsource: x\n---\nBuffer {{\n    area: Rect {{ x: 0, y: 0, width: {width}, height: {} }},\n    content: [\n",
        rows.len()
    );
    for row in rows {
        s.push_str(&format!("        \"{row}\",\n"));
    }
    s.push_str("    ],\n    styles: [\n        x: 0, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,\n    ]\n}\n");
    s
}

/// Asserts that each body leaks (and each `ok` body passes) in `.js` and
/// `.json5` fixtures.
pub(crate) fn assert_script_bodies(name: &str, leaks: &[&str], oks: &[&str]) {
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let (mut flagged, mut clean) = (Vec::new(), Vec::new());
    for (kind, bodies, out) in [("leak", leaks, &mut flagged), ("ok", oks, &mut clean)] {
        for (i, body) in bodies.iter().enumerate() {
            for ext in ["js", "json5"] {
                let path = format!("crates/a/tests/fixtures/{kind}{i}.{ext}");
                files.push((path.clone(), body.as_bytes().to_vec()));
                out.push(path);
            }
        }
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan(name, &files, &flagged, &clean);
}

pub(crate) fn check_fields(syn: Syntax, bad: &[&str], good: &[&str]) {
    for body in bad {
        assert!(!free_text_leaks(body, syn).is_empty(), "missed {body:?}");
    }
    for body in good {
        assert_eq!(
            free_text_leaks(body, syn),
            Vec::<String>::new(),
            "flagged {body:?}"
        );
    }
}

/// Asserts the exact keys `free_text_leaks` reports for each body.
pub(crate) fn assert_leaks(syn: Syntax, bodies: &[&str], expected: &[&str]) {
    for body in bodies {
        assert_eq!(free_text_leaks(body, syn), expected, "{syn:?} {body:?}");
    }
}
