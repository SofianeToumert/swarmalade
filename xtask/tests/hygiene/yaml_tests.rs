//! Tests of the YAML, `.snap` Rust `Debug` and ratatui `Buffer` readers (HYG-2).

use crate::lex::Syntax;
use crate::scan_repo;
use crate::support::{
    assert_leaks, assert_scan, assert_yaml_bodies, check_fields, ratatui_buffer, scratch_repo_with,
};

#[test]
fn hyg_2_toml_and_snapshot_bare_keys_are_checked() {
    let root = scratch_repo_with(
        "hygiene_bare_keys",
        &[
            ("README.md", b"title = \"prose in a readme is not toml\""),
            (
                "crates/viz/scenarios/leak.toml",
                b"[[agent]]\ntitle = \"fix the login bug\"\n",
            ),
            (
                "crates/viz/scenarios/ok.toml",
                b"[[agent]]\nname = \"demo: fanout\"\nid = \"a1\"\n",
            ),
            (
                "crates/viz/scenarios/array.toml",
                b"content = [\"demo: a\", \"real words\"]\n",
            ),
            (
                "crates/tui/tests/snapshots/leak.snap",
                b"---\nsource: crates/tui/tests/x.rs\n---\nNode { Message: \"real words\" }\n",
            ),
            (
                "crates/tui/tests/snapshots/yaml.snap",
                b"---\nsource: x\n---\n- summary: \"real words\"\n",
            ),
            (
                "crates/tui/tests/snapshots/ok.snap",
                b"---\nsource: x\n---\nNode { message: \"demo: x\", id: \"a1\" }\n",
            ),
        ],
    );
    let failures = scan_repo(&root, &[]);
    for flagged in [
        "crates/viz/scenarios/leak.toml",
        "crates/viz/scenarios/array.toml",
        "crates/tui/tests/snapshots/leak.snap",
        "crates/tui/tests/snapshots/yaml.snap",
    ] {
        assert!(
            failures.iter().any(|f| f.starts_with(flagged)),
            "{flagged} not flagged: {failures:?}"
        );
    }
    for clean in [
        "README.md",
        "crates/viz/scenarios/ok.toml",
        "crates/tui/tests/snapshots/ok.snap",
    ] {
        assert!(
            !failures.iter().any(|f| f.starts_with(clean)),
            "{clean} flagged: {failures:?}"
        );
    }
}

#[test]
fn hyg_2_rust_debug_wrappers_in_snapshots_are_checked() {
    let snap = |body: &str| format!("---\nsource: x\n---\n{body}\n").into_bytes();
    let some = snap(r#"Node { message: Some("real words") }"#);
    let pretty = snap("Node {\n    message: Some(\n        \"real words\",\n    ),\n}");
    let nested =
        snap("Node {\n    tool_input: ToolInput {\n        cmd: Some(\"rm -rf\"),\n    },\n}");
    let ok = snap(
        "Node {\n    message: Some(\n        \"demo: x\",\n    ),\n    summary: None,\n    tool_input: Input { id: Some(\"a1\") },\n}",
    );
    assert_scan(
        "hygiene_debug_wrappers",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/tui/tests/snapshots/some.snap", &some),
            ("crates/tui/tests/snapshots/pretty.snap", &pretty),
            ("crates/tui/tests/snapshots/nested.snap", &nested),
            ("crates/tui/tests/snapshots/ok.snap", &ok),
        ],
        &[
            "crates/tui/tests/snapshots/some.snap",
            "crates/tui/tests/snapshots/pretty.snap",
            "crates/tui/tests/snapshots/nested.snap",
        ],
        &["crates/tui/tests/snapshots/ok.snap"],
    );
}

#[test]
fn hyg_2_bare_keys_in_yaml_and_script_fixtures_are_checked() {
    assert_scan(
        "hygiene_yaml_script",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/a/tests/fixtures/plain.yaml", b"- summary: real words\n"),
            ("crates/a/tests/fixtures/block.yml", b"summary: |\n  real words\n"),
            ("crates/a/tests/fixtures/quoted.yml", b"title: 'real words'\n"),
            ("crates/a/tests/fixtures/plugin.js", b"export default { title: 'real words' };\n"),
            ("examples/plugin.ts", b"const x = { prompt: \"real words\" };\n"),
            ("crates/a/scenarios/s.mjs", b"export const message = 'x'; const y = { message: 'real' };\n"),
            ("crates/a/tests/fixtures/c.json5", b"{ description: 'real words' }\n"),
            (
                "crates/a/tests/fixtures/ok.yaml",
                b"summary: \"demo: x\"\ntitle: demo: y\nname:\n  - id: a1\ndescription: |\n  demo: z\nmessage: null\nnested:\n  summary: ''\n",
            ),
            (".github/workflows/ci.yml", b"name: CI\non: push\n"),
        ],
        &[
            "crates/a/tests/fixtures/plain.yaml",
            "crates/a/tests/fixtures/block.yml",
            "crates/a/tests/fixtures/quoted.yml",
            "crates/a/tests/fixtures/plugin.js",
            "examples/plugin.ts",
            "crates/a/scenarios/s.mjs",
            "crates/a/tests/fixtures/c.json5",
        ],
        &["crates/a/tests/fixtures/ok.yaml", ".github/workflows/ci.yml"],
    );
}

#[test]
fn hyg_2_yaml_block_and_flow_containers_are_checked() {
    let leaks: &[&str] = &[
        "tool_input:\n  cmd: rm -rf build\n",
        "content:\n  - hello there\n",
        "content:\n  - type: text\n    body: hello there\n",
        "content:\n- hello there\n",
        "content: [hello, there]\n",
        "tool_input: {cmd: rm -rf}\n",
        "- tool_input:\n    nested:\n      deeper: real words\n",
        "content:\n  - type: text\n    body: |\n      real words\n",
        "payload:\n  - [demo: a, real words]\n",
    ];
    let oks: &[&str] = &[
        "tool_input:\n  cmd: demo: ls\n  cwd: /home/dev/x\n  timeout: 5\nother: real words\n",
        "content:\n  - type: text\n    body: |\n      demo: a\n      more: lines\n  - ''\n  - demo: b\nnext: x\n",
        "content: [demo: a, \"demo: b\", 3, null, ~]\n",
        "tool_input: {cmd: demo: ls, type: text_block}\n",
        "name:\n  - id: a1\n# a comment\nsummary: demo: x\n",
    ];
    let mut files: Vec<(String, Vec<u8>)> = vec![("README.md".into(), b"demo: synthetic".to_vec())];
    let mut flagged = Vec::new();
    let mut clean = Vec::new();
    for (i, body) in leaks.iter().enumerate() {
        for path in [
            format!("crates/tui/tests/snapshots/leak{i}.snap"),
            format!("crates/a/tests/fixtures/leak{i}.yaml"),
        ] {
            let bytes = if path.ends_with(".snap") {
                format!("---\nsource: x\n---\n{body}")
            } else {
                body.to_string()
            };
            files.push((path.clone(), bytes.into_bytes()));
            flagged.push(path);
        }
    }
    for (i, body) in oks.iter().enumerate() {
        let path = format!("crates/a/tests/fixtures/ok{i}.yaml");
        files.push((path.clone(), body.as_bytes().to_vec()));
        clean.push(path);
    }
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let flagged: Vec<&str> = flagged.iter().map(String::as_str).collect();
    let clean: Vec<&str> = clean.iter().map(String::as_str).collect();
    assert_scan("hygiene_yaml_containers", &files, &flagged, &clean);
}

#[test]
fn hyg_2_ratatui_buffer_content_rows_are_exempt_in_snapshots() {
    let buffer = b"---\nsource: x\nexpression: terminal.backend().buffer()\n---\nBuffer {\n    area: Rect { x: 0, y: 0, width: 10, height: 2 },\n    content: [\n        \"\xe2\x94\x8c demo \xe2\x94\x80\xe2\x94\x80\xe2\x94\x90\",\n        \"\xe2\x94\x82 run    \xe2\x94\x82\",\n    ],\n    styles: [\n        x: 0, y: 0, fg: Reset, bg: Reset, underline: Reset, modifier: NONE,\n    ]\n}\n";
    assert_scan(
        "hygiene_buffer",
        &[
            ("README.md", b"demo: synthetic"),
            ("crates/tui/tests/snapshots/buffer.snap", buffer),
            ("crates/tui/tests/snapshots/plain.snap", b"---\nsource: x\n---\ncontent: [\"real words\"]\n"),
            (
                "crates/tui/tests/snapshots/other.snap",
                b"---\nsource: x\n---\nNode {\n    area: Rect { x: 0 },\n    content: [\n        \"real words\",\n    ],\n}\n",
            ),
            (
                "crates/tui/tests/snapshots/nested.snap",
                b"---\nsource: x\n---\nBuffer {\n    inner: Node {\n        content: [\"real words\"],\n    },\n}\n",
            ),
            (
                "crates/tui/tests/snapshots/after.snap",
                b"---\nsource: x\n---\nBuffer {\n    title: \"demo: t\",\n    content: [\"real words\"],\n}\n",
            ),
            (
                "crates/a/tests/fixtures/buffer.yaml",
                b"Buffer {\n    area: Rect { x: 0 },\n    content: [\n        \"real words\",\n    ],\n}\n",
            ),
        ],
        &[
            "crates/tui/tests/snapshots/plain.snap",
            "crates/tui/tests/snapshots/other.snap",
            "crates/tui/tests/snapshots/nested.snap",
            "crates/tui/tests/snapshots/after.snap",
            "crates/a/tests/fixtures/buffer.yaml",
        ],
        &["crates/tui/tests/snapshots/buffer.snap"],
    );
}

#[test]
fn hyg_2_leading_bom_and_single_quoted_keys_hide_nothing() {
    assert_yaml_bodies(
        "hygiene_bom_quotes",
        &[
            "\u{feff}tool_input:\n  cmd: rm -rf build\n",
            "\u{feff}content:\n  - real words\n",
            "'title': real words\n",
            "'tool_input':\n  cmd: rm -rf\n",
        ],
        &[
            "\u{feff}tool_input:\n  cmd: demo: ls\n",
            "'title': demo: x\n",
        ],
    );
}

#[test]
fn hyg_2_ratatui_buffer_exemption_needs_the_exact_debug_shape() {
    let snap = |body: &str| format!("---\nsource: x\n---\n{body}\n").into_bytes();
    let real = ratatui_buffer(6, &["demo  ", "│ ok │"]);
    let wide = real
        .replace("width: 6, height: 2", "width: 6, height: 1")
        .replace(
            "        \"demo  \",\n        \"│ ok │\",\n",
            "        \"界ab  \", // hidden by multi-width symbols: [(1, \" \")]\n",
        );
    let fake = [
        snap("Buffer {\n    content: [\n        \"fix the login bug for a customer\",\n    ],\n}"),
        snap("Buffer {\n    content: \"real words here\",\n}"),
        snap("Buffer {\n    content:\n        - real words\n}"),
        snap("Buffer { content: [ Node { cmd: \"rm -rf build\" } ] }"),
        snap("Transcript { buffer: Buffer { content: [\"user asked to fix the login bug\"] } }"),
        snap("Buffer { x: [ ), content: [\"real words\"] }"),
        ratatui_buffer(6, &["demo  ", "│ ok │"])
            .replace("    ],\n    styles", "    ),\n    styles")
            .into_bytes(),
        ratatui_buffer(6, &["real words"]).into_bytes(),
        real.replace("height: 2", "height: 1").into_bytes(),
        real.replace("height: 2", "height: 3").into_bytes(),
        real.replace("    styles: [", "    other: [").into_bytes(),
    ];
    let names: Vec<String> = (0..fake.len())
        .map(|i| format!("crates/tui/tests/snapshots/fake{i}.snap"))
        .collect();
    let mut files: Vec<(&str, &[u8])> = vec![
        ("README.md", b"demo: synthetic"),
        ("crates/tui/tests/snapshots/real.snap", real.as_bytes()),
        ("crates/tui/tests/snapshots/wide.snap", wide.as_bytes()),
    ];
    files.extend(
        names
            .iter()
            .map(String::as_str)
            .zip(fake.iter().map(Vec::as_slice)),
    );
    let flagged: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_scan(
        "hygiene_buffer_shape",
        &files,
        &flagged,
        &[
            "crates/tui/tests/snapshots/real.snap",
            "crates/tui/tests/snapshots/wide.snap",
        ],
    );
}

#[test]
fn hyg_2_yaml_flow_entries_do_not_inherit_a_key() {
    assert_yaml_bodies(
        "hygiene_yaml_flow_entries",
        &[
            "content: [type: x, real words]\n",
            "tool_input: {type: it's, cmd: rm -rf build}\n",
            "content: [type: x, \"real words\"]\n",
        ],
        &[
            "content: [type: x, demo: y, \"demo: z\"]\n",
            "tool_input: {type: it's, cmd: demo: ls}\n",
        ],
    );
}

#[test]
fn hyg_2_yaml_plain_parentheses() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "payload: {type: a), body: raw}",
                "payload: [demo: a), raw]",
                "payload: {body: Some('raw')}",
            ],
            &[
                "payload: {type: a), body: demo: x}",
                "payload: {type: a(b, body: Some('demo: x')}",
            ],
        );
    }
}

#[test]
fn hyg_2_yaml_doubled_quotes() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: '''raw'", "payload: ['''raw']"],
            &["payload: ['demo: it''s fine']"],
        );
    }
}

#[test]
fn hyg_2_scalar_boundaries() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: 1#raw", "Node { title: None, message: raw }"],
            &[
                "title: 1 # note",
                "Node { title: None, summary: false }",
                "summary: null # note",
            ],
        );
    }
}

#[test]
fn hyg_2_empty_blocks() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["title: |\n  raw", "payload:\n  body: >\n    raw"],
            &["title: |\n\nid: x", "payload:\n  body: >\n  type: x"],
        );
    }
}

#[test]
fn hyg_2_multiline_flow_scope() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &["payload:\n  type: [\n    'x',\n  ]\n  body: raw"],
            &["payload:\n  type: [\n    'x',\n  ]\n  body: demo: x"],
        );
    }
}

#[test]
fn hyg_2_grapheme_rows() {
    for row in ["e\u{301}", "👩‍💻", "🇨🇦"] {
        check_fields(
            Syntax::Snap,
            &[&ratatui_buffer(row.chars().count() as u16, &[row])],
            &[&ratatui_buffer(2, &["é│"])],
        );
    }
}

#[test]
fn hyg_2_yaml_context_keeps_adjacent_fields_visible() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "title: null, raw words",
                "summary: demo: x > y\n  title: raw",
                "summary: demo: x 'quote\nmessage: raw",
                "payload:\n  body: null, words",
            ],
            &[
                "title: demo: a, message: words",
                "title: |\n  demo: first\n  message: words",
                "title: Some(None)",
                "payload: {type:\u{2003}'x', body:\u{2003}'demo: x'}",
            ],
        );
    }
}

#[test]
fn hyg_2_multiline_field_boundaries() {
    for syn in [Syntax::Yaml, Syntax::Snap] {
        check_fields(
            syn,
            &[
                "Node {\n title: None, message: raw }",
                "payload: {type: x), body: raw}",
            ],
            &[
                "Node {\n title: None, message: false }",
                "{\n 'title': null, summary: 1 }",
                "{\n \"title\": null, summary: 1 }",
            ],
        );
    }
}

#[test]
fn hyg_2_block_member_span() {
    check_fields(
        Syntax::Yaml,
        &["tool_input:\n  type:\n    real question: 1"],
        &["tool_input:\n  type:\n    question: 1"],
    );
}

#[test]
fn hyg_2_flow_member_span() {
    check_fields(
        Syntax::Yaml,
        &[
            "tool_input: {type: {real question: 1}}",
            "tool_input: {type: {real (question): 1}}",
        ],
        &["tool_input: {type: {question: 1}}"],
    );
}

#[test]
fn hyg_2_flow_timestamp() {
    check_fields(
        Syntax::Yaml,
        &["payload: {timestamp: 12:34:56, 12: 1}"],
        &["payload: {timestamp: 12:34:56}"],
    );
}

#[test]
fn hyg_2_flow_adjacent_colon_keys() {
    // A word right before a `:` starts a member: `body:real` is `body: real`.
    assert_leaks(
        Syntax::Yaml,
        &[
            "tool_input: {type: {body:real words}}",
            "tool_input: {type: {body:\"real words\"}}",
            "tool_input: {type: {body :real}}",
            "tool_input: {type: [body:real]}",
        ],
        &["tool_input"],
    );
    assert_leaks(
        Syntax::Snap,
        &["tool_input: {id: {body:real words}}"],
        &["tool_input"],
    );
    // A structural word right before a `:` is no key: the entry is one
    // scalar, or a plain key up to a `:` followed by a blank.
    assert_leaks(
        Syntax::Yaml,
        &[
            "tool_input: {id:real question: real answer}",
            "tool_input: {type:real: words}",
            "tool_input: [type:real: words]",
            "tool_input: {type:a:b}",
            "tool_input: {type: x, id:real q: real a}",
            "tool_input: {id :real q: a}",
            "tool_input: {role:12:30}",
            "tool_input:\n  answers: {id:real question: real answer}",
        ],
        &["tool_input"],
    );
    assert_leaks(
        Syntax::Snap,
        &[
            "tool_input: {id:real question: real answer}",
            "Ev { tool_input: Some({id:real question: real answer}) }",
        ],
        &["tool_input"],
    );
    // A plain value under a structural key cannot hold a `: ` separator.
    assert_leaks(
        Syntax::Yaml,
        &["tool_input: {id: real question: real answer}"],
        &["tool_input"],
    );
    // Past an entry's start, a word before a `:` and a blank, a flow
    // indicator or the end is a key whatever came before it in the entry:
    // a quoted key, a quoted value, a nested container, a line break, a
    // comment.
    assert_leaks(
        Syntax::Yaml,
        &[
            "tool_input: {\"type\": x body: real}",
            "tool_input: {'id': x body: real}",
            "tool_input: {\"type\" : x body: real}",
            "tool_input: {\"tool_use_id\": x body: real}",
            "tool_input: {type: x\n  body: real}",
            "tool_input: {type: x\r\n  body: real}",
            "tool_input: {type: x # c\n  body: real}",
            "tool_input: {type: x\n\n  body: real}",
            "tool_input: [type: x\n  body: real]",
            "tool_input: {id:x\n  body: real}",
            "tool_input: {type: \"x\" body: real}",
            "tool_input: {type: 'x' body: real}",
            "tool_input: {\"type\": \"x\" body: real}",
            "tool_input: {type: {id: b} body: real}",
            "tool_input: {type: [x] body: real}",
        ],
        &["tool_input"],
    );
    assert_leaks(
        Syntax::Snap,
        &[
            "Ev { tool_input: Some({\"type\": x body: real}) }",
            "tool_input: Some(Ev { \"role\": user message_text: real })",
            "tool_input: {\n  type: x\n  body: real\n}",
        ],
        &["tool_input"],
    );
    // A timestamp in value position is one scalar, and so is a `:` with no
    // blank after it under a structural key.
    assert_leaks(
        Syntax::Yaml,
        &[
            "payload: {ts: 2026-01-01T12:00:00Z}",
            "tool_input: {type: {body:demo: x}}",
            "tool_input: {id:demo-1}",
            "tool_input: {type: http://x}",
        ],
        &[],
    );
}

#[test]
fn hyg_2_block_plain_scalars_are_whole() {
    // A block plain scalar is folded over its continuation lines and keeps a
    // trailing `,`: it is matched whole.
    check_fields(
        Syntax::Yaml,
        &[
            "summary: 1,",
            "title: None,",
            "tool_input:\n  - None,",
            "summary: 1\n  real words",
        ],
        &["summary: 1", "title: None", "tool_input:\n  - None"],
    );
}
