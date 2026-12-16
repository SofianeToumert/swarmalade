//! Tests of the TOML and script (`.js`, `.ts`, `.json5`) readers (HYG-2).

use crate::lex::Syntax;
use crate::support::{
    assert_leaks, assert_scan, assert_script_bodies, assert_yaml_bodies, check_fields,
};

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
fn hyg_2_toml_comment_after_token() {
    check_fields(
        Syntax::Toml,
        &["payload = [1# ]\n, 'raw']"],
        &["payload = [true# ]\n, 'demo: x']"],
    );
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
