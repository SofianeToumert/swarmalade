//! Tests of the free-text key vocabulary and JSON payload containers (HYG-2).

use crate::fields::non_demo_free_text;
use crate::lex::Syntax;
use crate::support::check_fields;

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
fn hyg_2_registry_former_names_are_free_text() {
    // Claude registry `formerNames` holds earlier provider names (privacy.md
    // CLR-2, HYG-2); a registry fixture timeline nests the file under `doc`.
    check_fields(
        Syntax::Json,
        &[
            r#"{"formerNames": ["real words"]}"#,
            r#"{"formerNames": ["demo: old", "real words"]}"#,
            r#"{"seq": 1, "doc": {"name": "real", "formerNames": []}}"#,
            r#"{"seq": 1, "doc": {"formerNames": ["real words"]}}"#,
            r#"{"former-names": ["real words"]}"#,
            r#"{"FORMER_NAMES": ["real words"]}"#,
        ],
        &[
            r#"{"formerNames": ["demo: old"]}"#,
            r#"{"formerNames": []}"#,
            r#"{"seq": 1, "doc": {"name": "demo: x", "formerNames": ["demo: old"]}}"#,
        ],
    );
    check_fields(
        Syntax::Yaml,
        &[
            "formerNames:\n  - real words\n",
            "formerNames: [real words]\n",
        ],
        &[
            "formerNames:\n  - demo: old\n",
            "formerNames: [demo: old]\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["formerNames = [\"real words\"]\n"],
        &["formerNames = [\"demo: old\"]\n"],
    );
}

#[test]
fn hyg_2_registry_tmux_and_waiting_for_are_free_text() {
    // Claude registry `tmux` holds a user-chosen tmux session name and
    // `waitingFor` holds unknown text (privacy.md CLR-3, HYG-2).
    check_fields(
        Syntax::Json,
        &[
            r#"{"tmux": "work:@1.%1"}"#,
            r#"{"waitingFor": "approve rm -rf build"}"#,
            r#"{"seq": 1, "doc": {"tmux": "work:@1.%1"}}"#,
            r#"{"TMUX": "work:@1.%1"}"#,
            r#"{"waiting-for": "approve rm -rf build"}"#,
        ],
        &[
            r#"{"tmux": "demo:demo-session:@1.%1"}"#,
            r#"{"waitingFor": "demo: approve"}"#,
            r#"{"tmux": null, "waitingFor": ""}"#,
        ],
    );
    check_fields(
        Syntax::Yaml,
        &["tmux: work:@1.%1\n", "waiting-for: approve rm -rf build\n"],
        &[
            "tmux: demo:demo-session:@1.%1\n",
            "waitingFor: 'demo: approve'\n",
            "tmux: null\n",
        ],
    );
    check_fields(
        Syntax::Toml,
        &["tmux = \"work:@1.%1\"\n"],
        &["tmux = \"demo:demo-session:@1.%1\"\n"],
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
