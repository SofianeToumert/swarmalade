//! Tests of the free-text field, closed-set and payload-container checks (HYG-2).

use crate::fields::{free_text_leaks, non_demo_free_text};
use crate::lex::Syntax;
use crate::scan_repo;
use crate::support::{
    assert_scan, assert_script_bodies, assert_yaml_bodies, check_fields, ratatui_buffer,
    scratch_repo_with,
};

#[test]
fn hyg_2_free_text_fields_must_be_demo_vocabulary() {
    assert_eq!(
        non_demo_free_text(r#"{"title": "fix the login bug"}"#),
        ["title"]
    );
    assert!(non_demo_free_text(r#"{"title": "demo: build the widget"}"#).is_empty());
    assert!(non_demo_free_text(r#"{"name": null, "summary": ""}"#).is_empty());
    assert_eq!(
        non_demo_free_text(r#"{"first_user_message":"hello"}"#),
        ["first_user_message"]
    );
}

#[test]
fn hyg_2_payload_and_transcript_keys_are_free_text() {
    for key in [
        "prompt",
        "content",
        "text",
        "tool_input",
        "tool_response",
        "command",
        "error",
        "transcript_path",
        "last_assistant_message",
        "task_description",
        "task_subject",
    ] {
        let leaked = format!(r#"{{"{key}": "real words"}}"#);
        assert_eq!(non_demo_free_text(&leaked), [key], "{key} not checked");
        let synthetic = format!(r#"{{"{key}": "demo: words"}}"#);
        assert!(
            non_demo_free_text(&synthetic).is_empty(),
            "{key}: demo rejected"
        );
        let empty = format!(r#"{{"{key}": ""}}"#);
        assert!(
            non_demo_free_text(&empty).is_empty(),
            "{key}: empty rejected"
        );
    }
    // Structured values are payload containers: their string leaves are checked
    // at every depth, and free-text keys inside them by their own keys too.
    assert!(non_demo_free_text(r#"{"tool_input": {"description": "demo: x"}}"#).is_empty());
    assert_eq!(
        non_demo_free_text(r#"{"tool_input": {"command": "rm -rf build"}}"#),
        ["tool_input", "command"]
    );
}

#[test]
fn hyg_2_free_text_keys_match_case_insensitively_and_in_camel_case() {
    assert_eq!(
        non_demo_free_text(r#"{"firstUserMessage": "hello"}"#),
        ["first_user_message"]
    );
    assert_eq!(non_demo_free_text(r#"{"Title": "fix it"}"#), ["title"]);
    assert_eq!(non_demo_free_text(r#"{"TITLE": "fix it"}"#), ["title"]);
    assert_eq!(
        non_demo_free_text(r#"{"lastAssistantMessage": "done"}"#),
        ["last_assistant_message"]
    );
    assert!(non_demo_free_text(r#"{"firstUserMessage": "demo: hi"}"#).is_empty());
    // A key that only contains a free-text key is not one.
    assert!(non_demo_free_text(r#"{"titleCase": true, "subtitle_x": "a"}"#).is_empty());
}

#[test]
fn hyg_2_tool_payload_leaf_keys_are_free_text() {
    for key in [
        "stdout",
        "stderr",
        "old_string",
        "new_string",
        "oldString",
        "pattern",
        "query",
        "url",
        "output",
    ] {
        let leaked = format!(r#"{{"{key}": "real words"}}"#);
        assert_eq!(non_demo_free_text(&leaked).len(), 1, "{key} not checked");
        let synthetic = format!(r#"{{"{key}": "demo: words"}}"#);
        assert!(
            non_demo_free_text(&synthetic).is_empty(),
            "{key}: demo rejected"
        );
    }
}

#[test]
fn hyg_2_bare_strings_in_arrays_under_free_text_keys_are_checked() {
    assert_eq!(
        non_demo_free_text(r#"{"content": ["hello there"]}"#),
        ["content"]
    );
    assert_eq!(
        non_demo_free_text(r#"{"content": [{"type": "x", "text": "demo: a"}, "leak"]}"#),
        ["content"]
    );
    assert!(non_demo_free_text(r#"{"content": ["demo: a", "", "demo: b"]}"#).is_empty());
    assert!(
        non_demo_free_text(r#"{"content": [{"type": "x", "text": "demo: a"}, 3, null]}"#)
            .is_empty()
    );
    // Structural leaf keys inside a container pass.
    assert!(non_demo_free_text(r#"{"content": [{"type": "text_block"}]}"#).is_empty());
}

#[test]
fn hyg_2_escaped_json_keys_inside_strings_are_checked() {
    assert_eq!(
        non_demo_free_text(r#"{"payload": "{\"command\":\"rm -rf build\"}"}"#),
        ["payload", "command"]
    );
    assert_eq!(
        non_demo_free_text(r#"{"payload": "{\"Prompt\": \"fix it\"}"}"#),
        ["payload", "prompt"]
    );
    assert!(
        non_demo_free_text(r#"{"payload": "{\"command\":\"demo: x\", \"text\": \"\"}"}"#)
            .is_empty()
    );
}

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
fn hyg_2_payload_container_leaves_are_checked_at_any_depth() {
    for leak in [
        r#"{"tool_response": {"originalFile": "fn main() {}"}}"#,
        r#"{"tool_response": {"structuredPatch": [{"oldStart": 1, "lines": ["-a", "+b"]}]}}"#,
        r#"{"payload": {"type": "exec_command_end", "aggregated_output": "build ok"}}"#,
        r#"{"payload": {"parsed_cmd": [{"type": "list_files", "cmd": "ls -la"}]}}"#,
        r#"{"payload": {"changes": {"unified_diff": "--- a/x"}}}"#,
        r#"{"tool_input": {"todos": [{"subject": "fix login"}]}}"#,
        r#"{"tool_input": {"todos": [{"activeForm": "fixing login"}]}}"#,
        r#"{"tool_input": {"questions": [{"question": "which db?"}]}}"#,
        r#"{"input": {"instructions": "be terse"}}"#,
        r#"{"arguments": "{\"cmd\":\"ls -la\"}"}"#,
        r#"{"input": "plain words"}"#,
        r#"{"input": "[fix the bug] now"}"#,
        r#"{"name": {"first": "real"}}"#,
    ] {
        assert!(!non_demo_free_text(leak).is_empty(), "{leak} passed");
    }
    for ok in [
        r#"{"tool_response": {"type": "text", "id": "x1", "tool_use_id": "toolu_test1", "originalFile": "demo: f", "structuredPatch": [{"oldStart": 3, "lines": ["demo: a", ""]}], "interrupted": false, "extra": null}}"#,
        r#"{"payload": {"type": "exec_command_end", "call_id": "c1", "aggregated_output": "demo: ok", "exit_code": 0}}"#,
        r#"{"arguments": "{\"cmd\":\"demo: ls\", \"timeout_ms\": 5}"}"#,
        r#"{"content": [{"type": "text_block"}]}"#,
        r#"{"tool_input": {"subagent_type": "Explore", "cwd": "/home/dev/x", "tool_name": "Bash", "agentId": "a1", "kind": "k", "role": "user", "status": "ok", "ts": "2026-01-01"}}"#,
        r#"{"input": ""}"#,
    ] {
        assert!(non_demo_free_text(ok).is_empty(), "{ok} flagged");
    }
}

#[test]
fn hyg_2_permission_suggestions_leaves_are_checked_at_any_depth() {
    for leak in [
        r#"{"permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "touch secret"}]}]}"#,
        r#"{"permission_suggestions": [{"type": "addDirectories", "directories": ["../real-project"]}]}"#,
        r#"{"permission_suggestions": [{"type": "setMode", "mode": "acceptEdits", "destination": "session"}]}"#,
    ] {
        assert!(!non_demo_free_text(leak).is_empty(), "{leak} passed");
    }
    for ok in [
        r#"{"permission_suggestions": [{"type": "addRules", "rules": [{"toolName": "demo: Bash", "ruleContent": "demo: touch demo-a.txt"}]}]}"#,
        r#"{"permission_suggestions": [{"type": "addDirectories", "directories": ["demo:/home/dev/demo"], "destination": "demo: session"}]}"#,
        r#"{"permission_suggestions": []}"#,
    ] {
        assert!(non_demo_free_text(ok).is_empty(), "{ok} flagged");
    }
}

#[test]
fn hyg_2_reason_is_a_closed_set_or_demo_text() {
    check_fields(
        Syntax::Json,
        &[
            // Claude `PermissionDenied` `reason` is classifier free text (CLH-15).
            r#"{"hook_event_name": "PermissionDenied", "reason": "blocked: force push to main"}"#,
            r#"{"reason": "Stop"}"#,
            r#"{"reason": "stop "}"#,
            r#"{"reason": ["stop"]}"#,
            r#"{"reason": {"code": "stop"}}"#,
            r#"{"payload": "{\"reason\":\"user typed this\"}"}"#,
            // A closed-set value is still free text on `PermissionDenied`.
            r#"{"hook_event_name": "PermissionDenied", "reason": "clear"}"#,
        ],
        &[
            r#"{"hook_event_name": "Interrupt", "reason": "permission_denied"}"#,
            // S4 (#11) `SessionEnd` reasons.
            r#"{"hook_event_name": "SessionEnd", "reason": "clear"}"#,
            r#"{"hook_event_name": "SessionEnd", "reason": "resume"}"#,
            r#"{"reason": "stop"}"#,
            r#"{"reason": "rewind"}"#,
            r#"{"reason": "other"}"#,
            r#"{"hook_event_name": "SessionEnd", "reason": "prompt_input_exit"}"#,
            r#"{"reason": "demo: [demo-policy] x"}"#,
            r#"{"reason": ""}"#,
            r#"{"reason": null}"#,
        ],
    );
    // The closed set holds only at the top-level key: inside a payload
    // container `reason` is an ordinary leaf and must stay `demo:`.
    check_fields(
        Syntax::Json,
        &[r#"{"tool_input": {"reason": "stop"}}"#],
        &[r#"{"tool_input": {"reason": "demo: stop"}}"#],
    );
    check_fields(
        Syntax::Yaml,
        &["reason: user typed this\n", "reason: 'Stop'\n"],
        &[
            "reason: stop\n",
            "reason: \"permission_denied\"\n",
            "reason: demo: x\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["reason = \"user typed this\"\n"],
        &["reason = \"other\"\n"],
    );
}

#[test]
fn hyg_2_registry_former_names_are_free_text() {
    // Claude registry `formerNames` holds earlier provider names (privacy.md
    // CLR-2); a registry fixture timeline nests the file under `doc`.
    check_fields(
        Syntax::Json,
        &[
            r#"{"formerNames": ["real words"]}"#,
            r#"{"formerNames": ["demo: old", "real words"]}"#,
            r#"{"seq": 1, "doc": {"name": "real", "formerNames": []}}"#,
            r#"{"seq": 1, "doc": {"formerNames": ["real words"]}}"#,
        ],
        &[
            r#"{"formerNames": ["demo: old"]}"#,
            r#"{"formerNames": []}"#,
            r#"{"seq": 1, "doc": {"name": "demo: x", "formerNames": ["demo: old"]}}"#,
        ],
    );
}

#[test]
fn hyg_2_registry_tmux_and_waiting_for_are_free_text() {
    // Claude registry `tmux` holds a user-chosen tmux session name and
    // `waitingFor` holds unknown text (privacy.md CLR-3).
    check_fields(
        Syntax::Json,
        &[
            r#"{"tmux": "work:@1.%1"}"#,
            r#"{"waitingFor": "approve rm -rf build"}"#,
            r#"{"seq": 1, "doc": {"tmux": "work:@1.%1"}}"#,
        ],
        &[
            r#"{"tmux": "demo:demo-session:@1.%1"}"#,
            r#"{"waitingFor": "demo: approve"}"#,
            r#"{"tmux": null, "waitingFor": ""}"#,
        ],
    );
}

#[test]
fn hyg_2_mcp_server_is_free_text() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"hook_event_name": "PermissionDenied", "mcp_server": "acme-internal"}"#,
            r#"{"mcpServer": "acme-internal"}"#,
        ],
        &[
            r#"{"mcp_server": "demo: server"}"#,
            r#"{"mcp_server": null}"#,
        ],
    );
}

#[test]
fn hyg_2_member_keys_inside_payload_containers_are_checked() {
    check_fields(
        Syntax::Json,
        &[
            // AskUserQuestion `answers` is keyed by the question text.
            r#"{"tool_input": {"answers": {"Which database should we use?": "demo: x"}}}"#,
            r#"{"tool_response": {"answers": {"real question": "demo: x"}}}"#,
            r#"{"tool_input": {"/home/dev/real-file.rs": 1}}"#,
            r#"{"tool_input": {"1st": true}}"#,
            r#"{"permission_suggestions": [{"rules": {"touch secret": null}}]}"#,
            r#"{"payload": "{\"real question\":\"demo: x\"}"}"#,
        ],
        &[
            r#"{"tool_input": {"answers": {"demo: which one?": "demo: x"}}}"#,
            r#"{"tool_input": {"answers": {"demo_key": "demo: x"}, "multiSelect": false}}"#,
            r#"{"tool_input": {"run_in_background": true, "subagent-type": "general-purpose"}}"#,
            r#"{"payload": "{\"demo: q\":\"demo: x\"}"}"#,
        ],
    );
    check_fields(
        Syntax::Yaml,
        &[
            "tool_input: {\"real question\": demo: x}\n",
            "tool_input:\n  \"real question\": demo: x\n",
        ],
        &[
            "tool_input: {\"demo: q\": demo: x}\n",
            "tool_input:\n  answers:\n    demo_key: demo: x\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &[
            "tool_input = { \"real question\" = \"demo: x\" }\n",
            "[tool_input]\n\"real question\" = \"demo: x\"\n",
            "tool_input.\"real question\" = \"demo: x\"\n",
        ],
        &[
            "tool_input = { answers = { \"demo: q\" = \"demo: x\" } }\n",
            "[tool_input]\nanswers.demo_key = \"demo: x\"\n",
        ],
    );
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
fn hyg_2_toml_multi_line_strings_are_checked() {
    assert_scan(
        "hygiene_toml_triple",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"title = \"\"\"\nfix the login bug\"\"\"\n"),
            ("scenarios/b.toml", b"title = '''real words'''\n"),
            ("scenarios/c.toml", b"title = \"\"\"\\\n    real words\"\"\"\n"),
            ("scenarios/d.toml", b"title = '''\nreal words\n'''\n"),
            (
                "scenarios/ok.toml",
                b"a.title = \"\"\"\ndemo: x\"\"\"\nb.title = \"\"\"\\\n   demo: y\"\"\"\nc.title = \"\"\"\"\"\"\nd.title = '''\ndemo: z'''\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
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
fn hyg_2_toml_tables_and_dotted_keys_are_checked() {
    assert_scan(
        "hygiene_toml_tables",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"[tool_input]\ncmd = \"rm -rf build\"\n"),
            ("scenarios/b.toml", b"tool_input.cmd = \"rm -rf build\"\n"),
            ("scenarios/c.toml", b"[[content]]\ntext2 = \"real words\"\n"),
            ("scenarios/d.toml", b"[agent.tool_input]\nargs = [\"demo: a\", \"real\"]\n"),
            ("scenarios/e.toml", b"[agent]\n\"tool_input\".\"cmd\" = '''\nreal words'''\n"),
            (
                "scenarios/ok.toml",
                b"[[agent]]\nfree = \"not a checked key\"\nnote = \"\"\"\ndemo: x\n[tool_input]\n\"\"\"\nafter = \"a header in a string opens nothing\"\n[tool_input]\ncmd = \"demo: ls\"\ntype = \"text\"\ncall_id = \"c1\"\nn = 3\n[[agent]]\nfree = \"scope ended\"\ntool_input.timeout = 5\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
            "scenarios/e.toml",
        ],
        &["scenarios/ok.toml"],
    );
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
fn hyg_2_comments_in_containers_hide_nothing() {
    assert_scan(
        "hygiene_toml_comments",
        &[
            ("README.md", b"demo: synthetic"),
            (
                "scenarios/a.toml",
                b"[agent]\nargs = [\n  # don't\n  \"demo: a\",\n]\n[tool_input]\ncmd = \"rm -rf build\"\n",
            ),
            (
                "scenarios/b.toml",
                b"[tool_input]\ncall_id = [\n  # don't\n  \"c1\",\n]\ncmd = \"rm -rf build\"\n",
            ),
            (
                "scenarios/c.toml",
                b"content = [\n  # it's\n  \"demo: a\", # don't\n  \"real words\",\n]\n",
            ),
            // A leak early in a container must not end the walk mid-container.
            (
                "scenarios/d.toml",
                b"[agent]\nargs = [\"real\", \"\"\"\nk = '''\n\"\"\", \"y\"]\n[tool_input]\ncmd = \"rm -rf build\"\nx = '''z'''\n",
            ),
            (
                "scenarios/ok.toml",
                b"[tool_input]\nargs = [\n  # it's a \"quoted\" note\n  \"demo: a\",\n]\ncmd = \"demo: ls\" # don't\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
    );
    assert_yaml_bodies(
        "hygiene_yaml_flow_comments",
        &["content: [demo: a, # it's\n  real words]\n"],
        &["content: [demo: a, # it's \"quoted\"\n  demo: b]\n"],
    );
}

#[test]
fn hyg_2_toml_dotted_keys_inside_inline_tables_are_checked() {
    assert_scan(
        "hygiene_toml_inline_dotted",
        &[
            ("README.md", b"demo: synthetic"),
            ("scenarios/a.toml", b"agent = { tool_input.cmd = \"rm -rf build\" }\n"),
            ("scenarios/b.toml", b"x = [{ tool_input.cmd = \"rm -rf build\" }]\n"),
            ("scenarios/c.toml", b"x = { \"tool_input\".'cmd' = \"rm -rf build\" }\n"),
            ("scenarios/d.toml", b"[agent]\nx.tool_input.cmd = \"rm -rf build\"\n"),
            (
                "scenarios/ok.toml",
                b"agent = { tool_input.cmd = \"demo: ls\", tool_input.call_id = \"c1\", \"a\".\"b\" = \"free\" }\n",
            ),
        ],
        &[
            "scenarios/a.toml",
            "scenarios/b.toml",
            "scenarios/c.toml",
            "scenarios/d.toml",
        ],
        &["scenarios/ok.toml"],
    );
}

#[test]
fn hyg_2_toml_container_keys_are_identifier_like() {
    // A bare key with bytes TOML does not allow is still a key, not part of
    // the structural key before it, and the key itself must be
    // identifier-like: with a `demo:` value it flags on the key alone.
    assert_leaks(
        Syntax::Toml,
        &[
            "tool_input = { type = { a+b = 'demo: x' } }",
            "tool_input = { type = 'x', héllo = 'demo: x' }",
            "tool_input = { type = { a/b = 'demo: x' } }",
            "tool_input = { kind = [ { x@y = 'demo: x' } ] }",
        ],
        &["tool_input"],
    );
    assert_leaks(
        Syntax::Toml,
        &[
            "tool_input = { type = 'x', a+b = 'real' }",
            "tool_input = { type = { a+b = 'real' } }",
            "tool_input = { type = { a/b = 'real' } }",
            "tool_input = { type = { héllo = 'real' } }",
            "tool_input = { kind = [ { x@y = 'real' } ] }",
            "[a]\ntool_input = { id = 'x', b/c = 'real' }",
        ],
        &["tool_input"],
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
fn hyg_2_script_comments_hide_nothing() {
    assert_script_bodies(
        "hygiene_script_comments",
        &[
            "const x = {\n  tool_input: {\n    type: 'exec', // the agent's shell\n    cmd: 'rm -rf build',\n  },\n};\n",
            "{ payload: { type: 'x', // don't\n  body: 'real words' } }\n",
            "{ payload: { kind: 'a', /* don't */ file_path: 'notes for alice', body: 'real words' } }\n",
            "{ payload: { kind: \"a\", // say \"hi\n body: \"real words\" } }\n",
            "{ title: // don't\n  'real words' }\n",
            "{ title: /* it's */ 'real words' }\n",
        ],
        &[
            "{ payload: { kind: 'a', // don't\n  body: 'demo: x' } }\n",
            "{ payload: { kind: 'a', /* it's \"quoted\" */ body: 'demo: x' } }\n",
            "{ title: /* it's */ 'demo: x', url: 'demo: http://x' } // don't\n",
        ],
    );
}

#[test]
fn hyg_2_script_template_literals_are_strings() {
    assert_script_bodies(
        "hygiene_script_templates",
        &[
            "{ payload: { kind: 'a', body: `real words` } }\n",
            "export default { title: `real words` };\n",
            "{ payload: { kind: `it's`, body: `real \\` words` } }\n",
            "{ title: dedent`real words` }\n",
            "{ payload: { kind: 'a', body: dedent`real words` } }\n",
            "{ payload: { body: String.raw`real words` } }\n",
        ],
        &[
            "export default { title: `demo: x`, payload: { kind: `a`, body: `demo: y` } };\n",
            "{ title: dedent`demo: x` }\n",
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
fn hyg_2_escaped_json_gaps() {
    check_fields(
        Syntax::Json,
        &[r#"{"other":"{\n\"title\"\t:\r\"raw\"}"}"#],
        &[r#"{"payload":"\n{\n\"type\"\t:\r\"x\",\n\"title\": \"demo: x\"}\t"}"#],
    );
}

#[test]
fn hyg_2_incomplete_payloads() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"payload":"{\"id\":\"x\""}"#,
            r#"{"payload":"[\"demo: x"}"#,
            r#"{"payload":"["#,
            r#"{"payload":"[] tail"}"#,
        ],
        &[r#"{"payload":"[\"demo: x\"]"}"#],
    );
}

#[test]
fn hyg_2_matching_delimiters() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"arguments":"[{]}"}"#,
            r#"{"input":"[}"}"#,
            r#"{"payload":[{"id":"x"]}"#,
        ],
        &[r#"{"arguments":"[{}]"}"#],
    );
}

#[test]
fn hyg_2_nested_encoded_containers() {
    for key in ["payload", "arguments", "input"] {
        let wrap = |s: &str| format!(r#"{{"content":{{"{key}":"{s}"}}}}"#);
        check_fields(
            Syntax::Json,
            &[&wrap(r#"{\"body\":\"raw\"}"#), &wrap("[] tail")],
            &[&wrap(r#"{\"body\":\"demo: x\"}"#)],
        );
    }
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
fn hyg_2_toml_comment_after_token() {
    check_fields(
        Syntax::Toml,
        &["payload = [1# ]\n, 'raw']"],
        &["payload = [true# ]\n, 'demo: x']"],
    );
}

#[test]
fn hyg_2_mixed_case_canonical_keys() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"tItLe":"raw"}"#,
            r#"{"tOoL_InPuT":{"body":"raw"}}"#,
            r#"{"firstUserMessage":"raw"}"#,
        ],
        &[r#"{"tItLe":"demo: x","payload":{"tYpE":"x"}}"#],
    );
}

#[test]
fn hyg_2_unicode_boundaries() {
    check_fields(
        Syntax::Json,
        &["\"title\"\u{2003}:\u{a0}\"raw\""],
        &["\"payload\": {\u{2003}\"type\":\u{a0}\"x\"}"],
    );
    check_fields(
        Syntax::Yaml,
        &["title:\u{2003}'raw'"],
        &["title:\u{2003}'demo: x'"],
    );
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
fn hyg_2_toml_path_prefixes() {
    check_fields(
        Syntax::Toml,
        &["1.payload.body = 'raw'", "x = { -a.input.body = 'raw' }"],
        &["1.payload.id = 'x'", "-a.input.body = 'demo: x'"],
    );
}

#[test]
fn hyg_2_toml_member_keys_start_after_the_first_checked_segment() {
    check_fields(
        Syntax::Toml,
        &[
            "[tool_input.\"real question\"]\ncmd = \"demo: x\"\n",
            "tool_input.\"real question\".cmd = \"demo: x\"\n",
        ],
        &[
            "[\"real question\".tool_input]\ncmd = \"demo: x\"\n",
            "\"real question\".tool_input.cmd = \"demo: x\"\n",
        ],
    );
}

#[test]
fn hyg_2_key_positions() {
    check_fields(
        Syntax::Script,
        &[
            "{x: 'demo: x', /* x */ title: 'raw'}",
            r#"{x: 'demo: {\"title\":\"raw\"}'}"#,
        ],
        &[
            "{title: \"demo: title: 'raw'\"}",
            "// title: 'raw'",
            "/* 'title': 'raw' */",
        ],
    );
    check_fields(
        Syntax::Yaml,
        &["- title: raw"],
        &[
            "summary: demo: title: words",
            "# title: raw",
            "title: 'demo: message: words'",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["x = { title = 'raw' }"],
        &["title = \"demo: name = 'words'\"", "# input.body = 'raw'"],
    );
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
fn hyg_2_encoded_json_only_for_direct_member_strings() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"payload":["{\"body\":\"demo: x\"}"]}"#,
            r#"{"payload":"{\"type\":\"x\"}"#,
        ],
        &[r#"{"payload":{"arguments":"{\"type\":\"x\"}"}}"#],
    );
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
fn hyg_2_mixed_case_reason() {
    check_fields(
        Syntax::Json,
        &[r#"{"reAson":"private explanation"}"#],
        &[r#"{"reAson":"stop"}"#],
    );
}

#[test]
fn hyg_2_script_member_start() {
    check_fields(
        Syntax::Script,
        &[
            "tool_input: {answers: {客户姓名: 'demo: x'}}",
            "tool_input: {$name: 1}",
        ],
        &["tool_input: {_name: 1}"],
    );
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
fn hyg_2_complete_reason() {
    check_fields(
        Syntax::Yaml,
        &[
            "reason: stop\n  for review",
            "reason: stop,",
            "{reason: stop\n  for review}",
        ],
        &[
            "reason: stop # comment\nid: 1",
            "{reason: stop, id: 1}",
            "- reason: stop\n  id: 1",
        ],
    );
}

#[test]
fn hyg_2_denial_event_scope() {
    check_fields(
        Syntax::Json,
        &[
            r#"{"hook_event_name":"PermissionDenied","reason":"other"}"#,
            r#"{"reAson":"stop","hook_event_name":"PermissionDenied"}"#,
            r#"[{"reason":"other","hook_event_name":"PermissionDenied"},{"hook_event_name":"Interrupt"}]"#,
            r#"{"event":"{\"hook_event_name\":\"PermissionDenied\",\"reason\":\"other\"}"}"#,
        ],
        &[
            r#"[{"reason":"other","hook_event_name":"Interrupt"},{"hook_event_name":"PermissionDenied","reason":"demo: x"}]"#,
            r#"{"hook_event_name":"PermissionDenied","child":{"reason":"stop"}}"#,
        ],
    );
    check_fields(
        Syntax::Yaml,
        &[
            "- 'hook_event_name': PermissionDenied\n  reason: other",
            "  reason: other\n  hook_event_name: PermissionDenied",
            "hook_event_name: PermissionDenied\ninfo: it's fine\nreason: stop",
            "reason: other\nhook_event_name: PermissionDenied",
            "{hook_event_name: PermissionDenied, reason: stop}",
        ],
        &[
            "info: demo: hook_event_name: PermissionDenied\nreason: stop",
            "- hook_event_name: PermissionDenied\n  reason: 'demo: x'\n- reason: stop",
        ],
    );
    check_fields(
        Syntax::Script,
        &["{reason: 'other', hook_event_name: 'PermissionDenied'}"],
        &[],
    );
    check_fields(
        Syntax::Toml,
        &["hook_event_name = 'PermissionDenied'\nreason = 'other'"],
        &[],
    );
}

/// Asserts the exact keys `free_text_leaks` reports for each body.
fn assert_leaks(syn: Syntax, bodies: &[&str], expected: &[&str]) {
    for body in bodies {
        assert_eq!(free_text_leaks(body, syn), expected, "{syn:?} {body:?}");
    }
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
fn hyg_2_denial_scope_survives_prose_quotes() {
    assert_leaks(
        Syntax::Json,
        &[
            "A 5\" display.\n{\"hook_event_name\":\"PermissionDenied\",\"reason\":\"stop\"}",
            "A 5\" display {\"hook_event_name\":\"PermissionDenied\",\"reason\":\"stop\"}",
            "{\"reason\":\"stop\",\"x\":[1,{\"a\":\"b\"}],\"hook_event_name\":\"PermissionDenied\"}",
        ],
        &["reason"],
    );
    // Whitespace around the `:` or the `,` shifts nothing, escaped or not.
    assert_leaks(
        Syntax::Json,
        &[
            "{\"hook_event_name\": \"PermissionDenied\", \"reason\": \"stop\"}",
            "{\n  \"hook_event_name\": \"PermissionDenied\",\n  \"reason\": \"other\"\n}",
            "{\"hook_event_name\" : \"PermissionDenied\" , \"reason\" : \"stop\"}",
            "{\"x\": \"{\\\"hook_event_name\\\" : \\\"PermissionDenied\\\" , \\\"reason\\\" : \\\"stop\\\"}\"}",
            "{\"x\": \"{\\n  \\\"hook_event_name\\\": \\\"PermissionDenied\\\",\\n  \\\"reason\\\": \\\"stop\\\"\\n}\"}",
        ],
        &["reason"],
    );
    assert_leaks(
        Syntax::Json,
        &[
            "A 5\" display.\n{\"hook_event_name\":\"PermissionDenied\",\"x\":{\"reason\":\"stop\"}}",
            "{\"hook_event_name\":\"PermissionDenied\"}\n{\"reason\":\"stop\"}",
        ],
        &[],
    );
}

#[test]
fn hyg_2_denial_scope_matches_closers() {
    assert_leaks(
        Syntax::Yaml,
        &[
            "{hook_event_name: PermissionDenied, info: a (b, reason: stop}",
            "{hook_event_name: PermissionDenied, info: a b), reason: stop}",
            "info: (x\nhook_event_name: PermissionDenied\nreason: stop",
            "- hook_event_name: Some(PermissionDenied)\n  reason: stop",
        ],
        &["reason"],
    );
    assert_leaks(
        Syntax::Snap,
        &["Ev { hook_event_name: Some(\"PermissionDenied\"), reason: Some(\"stop\") }"],
        &["reason"],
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
