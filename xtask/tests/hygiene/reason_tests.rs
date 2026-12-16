//! Tests of the closed-set `reason` key and its `PermissionDenied` tie (HYG-2, CLH-15).

use crate::lex::Syntax;
use crate::support::{assert_leaks, check_fields};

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
            // `SessionEnd` reasons (fixtures `claude/registry/clear`,
            // `claude/registry/resume-in-session`).
            r#"{"hook_event_name": "SessionEnd", "reason": "clear"}"#,
            r#"{"hook_event_name": "SessionEnd", "reason": "resume"}"#,
            // One set for every event: a `SessionEnd` value passes on `Interrupt` (HYG-2).
            r#"{"hook_event_name": "Interrupt", "reason": "resume"}"#,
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
fn hyg_2_mixed_case_reason() {
    check_fields(
        Syntax::Json,
        &[r#"{"reAson":"private explanation"}"#],
        &[r#"{"reAson":"stop"}"#],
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
fn hyg_2_toml_dotted_denial_reasons() {
    for reason in ["resume", "clear"] {
        check_fields(
            Syntax::Toml,
            &[
                &format!("event.hook_event_name = 'PermissionDenied'\nevent.reason = '{reason}'"),
                &format!("event.reason = '{reason}'\nevent.hook_event_name = 'PermissionDenied'"),
                &format!(
                    "outer.'event' . \"reason\" = '{reason}'\nouter.event.'hook_event_name' = 'PermissionDenied'"
                ),
                &format!(
                    "outer = {{ event.hook_event_name = 'PermissionDenied', event.reason = '{reason}' }}"
                ),
            ],
            &[],
        );
    }
}

#[test]
fn hyg_2_toml_denial_parent_scope() {
    assert_leaks(
        Syntax::Toml,
        &[
            "event.hook_event_name = 'PermissionDenied'\nevent.reason = 'demo: denied'",
            "event.hook_event_name = 'SessionEnd'\nevent.reason = 'resume'",
            "a.hook_event_name = 'PermissionDenied'\nb.hook_event_name = 'SessionEnd'\nb.reason = 'clear'",
            "event.hook_event_name = 'PermissionDenied'\nreason = 'resume'",
            "hook_event_name = 'PermissionDenied'\nevent.reason = 'clear'",
            "'a.b'.hook_event_name = 'PermissionDenied'\na.b.reason = 'resume'",
            "[a]\nevent.hook_event_name = 'PermissionDenied'\n[b]\nevent.reason = 'clear'",
        ],
        &[],
    );
}

#[test]
fn hyg_2_toml_denial_escaped_parents() {
    check_fields(
        Syntax::Toml,
        &[
            r#""ev\u0065nt".hook_event_name = "PermissionDenied"
event."reason" = "clear""#,
            r#"outer."ev\U00000065nt".reason = "resume"
outer.event.hook_event_name = "PermissionDenied""#,
            r#"'ev\u0065nt'.hook_event_name = "PermissionDenied"
"ev\\u0065nt".reason = "clear""#,
        ],
        &[
            r#"'ev\u0065nt'.hook_event_name = "PermissionDenied"
event.reason = "clear""#,
            r#""ev\u0065nt".hook_event_name = "PermissionDenied"
'ev\u0065nt'.reason = "resume""#,
        ],
    );
}

#[test]
fn hyg_2_toml_denial_json_in_dotted_keys() {
    assert_leaks(
        Syntax::Toml,
        &[
            r#"x."{\"hook_event_name\":\"PermissionDenied\",\"reason\":\"resume\"}" = 1"#,
            r#""é"."{\"reason\":\"clear\",\"hook_event_name\":\"PermissionDenied\"}".x = 1"#,
        ],
        &["reason"],
    );
}
