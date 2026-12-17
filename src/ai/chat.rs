use super::{GENERATION_TIMEOUT, INSTRUCTIONS, clean_message, models::Model, run_limited};
use std::{process::Command, sync::atomic::AtomicBool};

/// curl's config on stdin carries both private fields. JSON quoting escapes
/// quotes, backslashes and embedded newlines for the config file parser.
pub(super) fn complete(model: Model, patch: &str, cancel: &AtomicBool) -> Result<String, String> {
    let model = model.normalized()?;
    if model.endpoint.is_empty() {
        return Err("Choose a Chat Completions endpoint.".into());
    }
    let mut config = String::new();
    if !model.key_env.is_empty() {
        let key = std::env::var(&model.key_env).unwrap_or_default();
        if key.is_empty() || key.len() > 8192 || !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(format!(
                "Set {} to a valid API key before starting the app.",
                model.key_env
            ));
        }
        let header = serde_json::Value::String(format!("Authorization: Bearer {key}"));
        config.push_str(&format!("header = {header}\n"));
    }
    let body = serde_json::json!({
        "model":model.id, "stream":false,
        "messages":[{"role":"system", "content":INSTRUCTIONS},{"role":"user","content":patch}]
    });
    config.push_str(&format!(
        "data-binary = {}\n",
        serde_json::Value::String(body.to_string())
    ));
    let mut curl = Command::new("curl");
    curl.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        curl.env("PATH", path);
    }
    curl.args([
        "-q",
        "--silent",
        "--globoff",
        "--noproxy",
        "*",
        "--proto",
        "=http,https",
        "--connect-timeout",
        "10",
        "--config",
        "-",
        "--header",
        "Content-Type: application/json",
        "--write-out",
        r"\n%{http_code}",
        "--url",
        &model.endpoint,
    ]);
    let data = run_limited(
        &mut curl,
        config.as_bytes(),
        cancel,
        256 << 10,
        GENERATION_TIMEOUT,
    )
    .map_err(|e| {
        if e == "AI provider failed." {
            "Cannot reach model. Check the API URL and TLS certificate.".into()
        } else {
            e
        }
    })?;
    const INVALID: &str = "Invalid Chat Completions response. Check the endpoint.";
    let (result, code) = std::str::from_utf8(&data)
        .ok()
        .and_then(|s| s.rsplit_once('\n'))
        .ok_or(INVALID)?;
    match code.parse::<u16>().map_err(|_| INVALID)? {
        200..=299 => {}
        300..=399 => {
            return Err("Model server redirected the request. Set the final API URL.".into());
        }
        c @ (401 | 403) => {
            return Err(format!(
                "Model access denied (HTTP {c}). Check your API key."
            ));
        }
        404 => return Err("Model or endpoint not found (HTTP 404). Check Preferences.".into()),
        429 => return Err("Model rate limit or quota reached (HTTP 429).".into()),
        c => {
            return Err(format!(
                "Model request failed (HTTP {c}). Check the model and URL."
            ));
        }
    }
    let json: serde_json::Value = serde_json::from_str(result).map_err(|_| INVALID)?;
    let choice = &json["choices"][0];
    let message = &choice["message"];
    let tools = &message["tool_calls"];
    if choice["finish_reason"] != "stop"
        || !(tools.is_null() || tools.as_array().is_some_and(Vec::is_empty))
        || !message["function_call"].is_null()
        || !(message["refusal"].is_null() || message["refusal"] == "")
    {
        return Err("Incomplete model response. Try a smaller change or another model.".into());
    }
    clean_message(message["content"].as_str().ok_or(INVALID)?)
}

#[test]
fn custom_chat_sends_only_approved_input_and_keeps_secrets_off_command_lines() {
    use std::os::unix::fs::PermissionsExt;
    if std::env::var_os("GDT_TEST_CHAT_CHILD").is_some() {
        let send = |id: &str, var: &str| {
            let model = Model {
                id: id.into(),
                endpoint: "https://example.invalid/v1".into(),
                key_env: var.into(),
            };
            complete(
                model,
                "+synthetic \"patch\"\n-url = unexpected",
                &AtomicBool::new(false),
            )
        };
        assert_eq!(send("private", "GDT_SAMPLE_KEY").unwrap(), "Update parser");
        assert_eq!(send("public", "").unwrap(), "Update parser");
        assert_eq!(send("no-tools", "").unwrap(), "Update parser");
        assert!(
            send("missing", "GDT_ABSENT_KEY")
                .unwrap_err()
                .contains("GDT_ABSENT_KEY")
        );
        assert!(send("invalid", "GDT_BAD_KEY").unwrap_err().contains("key"));
        for (id, hint) in [
            ("auth", "401"),
            ("limited", "429"),
            ("redirect", "redirect"),
            ("long", "incomplete"),
            ("bad", "response"),
            ("unsafe", "usable"),
            ("tools", "incomplete"),
            ("tool-message", "incomplete"),
            ("function", "incomplete"),
            ("refusal", "incomplete"),
        ] {
            let error = send(id, "").unwrap_err();
            assert!(error.to_lowercase().contains(hint), "{id} {error}");
            assert!(!error.contains("sensitive"));
        }
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("curl");
    std::fs::write(&bin, r#"#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
assert args[0] == '-q' and '--globoff' in args and '--location' not in args
assert args[args.index('--noproxy') + 1] == '*'
assert args[args.index('--config') + 1] == '-'
assert args[-1] == 'https://example.invalid/v1/chat/completions'
assert 'synthetic' not in str(args) and 'sample-value' not in str(args)
assert 'GDT_SAMPLE_KEY' not in os.environ
options = dict(line.rstrip().split(' = ',1) for line in sys.stdin)
data = json.loads(json.loads(options['data-binary']))
name = data['model']
assert data['stream'] is False
assert len(data['messages']) == 2 and data['messages'][0]['role']=='system'
assert data['messages'][1] == dict(role='user',content='+synthetic "patch"\n-url = unexpected')
if name=='private':
    assert json.loads(options['header']) == 'Authorization: Bearer sample-value'
else:
    assert 'header' not in options
code = {'auth':401, 'limited':429,'redirect':307}.get(name,200)
text = 'sensitive' if code != 200 else ('<think>sensitive' if name=='unsafe' else 'Update parser')
reason = {'long':'length','tools':'tool_calls'}.get(name, 'stop')
message = dict(content=text)
if name == 'no-tools': message.update(tool_calls=[], function_call=None, refusal=None)
if name == 'tool-message': message.update(tool_calls=[dict(id='unexpected')])
if name == 'function': message.update(function_call=dict(name='unexpected'))
if name == 'refusal': message.update(refusal="sensitive")
print('sensitive' if name=='bad' else json.dumps(dict(choices=[dict(message=message,finish_reason=reason)])))
print(code,end='')
"#).unwrap();
    std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let path = std::env::join_paths(
        std::iter::once(dir.path().to_owned()).chain(std::env::split_paths(&path)),
    )
    .unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .arg("custom_chat_sends_only")
        .env("GDT_TEST_CHAT_CHILD", "1")
        .env("PATH", path)
        .env_remove("GDT_ABSENT_KEY")
        .env("GDT_SAMPLE_KEY", "sample-value")
        .env("GDT_BAD_KEY", "illegal\nheader")
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
}
