use std::{
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

/// Keep provider diagnostics, prompts and model output out of logs. Give
/// wrappers and their children a dedicated process group for cancellation.
fn run_limited(
    cmd: &mut Command,
    input: &[u8],
    cancel: &AtomicBool,
    limit: u64,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    use rustix::process::{Pid, Signal, kill_process_group};
    const FAILED: &str = "AI provider failed.";
    const CANCELLED: &str = "AI request cancelled.";
    if cancel.load(Ordering::Relaxed) {
        return Err(CANCELLED.into());
    }
    let mut child = cmd
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot start the AI provider. Check the required program on PATH.")?;
    let group = Pid::from_raw(child.id() as i32);
    let mut stdin = child.stdin.take().ok_or(FAILED)?;
    let stdout = child.stdout.take().ok_or(FAILED)?;
    let data = input.to_vec();
    let writer = thread::spawn(move || stdin.write_all(&data));
    let reader = thread::spawn(move || {
        let mut output = Vec::new();
        stdout
            .take(limit.saturating_add(1))
            .read_to_end(&mut output)
            .map(|_| output)
    });
    let start = Instant::now();
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err(CANCELLED);
        }
        if start.elapsed() >= timeout {
            break Err("AI request timed out.");
        }
        if reader.is_finished() && writer.is_finished() {
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Err(_) => break Err(FAILED),
                Ok(None) => {}
            }
        }
        thread::sleep(Duration::from_millis(20));
    };
    if result.is_err() {
        if let Some(pid) = group {
            let _ = kill_process_group(pid, Signal::KILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    let status = result?;
    let output = reader.join().map_err(|_| FAILED)?.map_err(|_| FAILED)?;
    if output.len() as u64 > limit {
        return Err("AI response too large.".into());
    }
    if !status.success() || !writer.join().is_ok_and(|r| r.is_ok()) {
        return Err(FAILED.into());
    }
    Ok(output)
}

#[cfg(test)]
#[test]
fn ai_process_limits_output_sanitizes_errors_and_stops_on_cancel() {
    let cancel = AtomicBool::new(false);
    let run =
        |cmd: &mut Command| run_limited(cmd, b"synthetic", &cancel, 32, Duration::from_secs(2));
    assert_eq!(run(&mut Command::new("cat")).unwrap(), b"synthetic");
    let error = run(Command::new("sh").args(["-c", "echo private >&2;exit 1"])).unwrap_err();
    assert!(!error.contains("private"));
    assert!(
        run(Command::new("sh").args(["-c", "printf '%0500d' 0"]))
            .unwrap_err()
            .contains("large")
    );
    let start = std::time::Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(75));
            cancel.store(true, Ordering::Relaxed);
        });
        assert!(
            run(Command::new("sh").args(["-c", "sleep 30"]))
                .unwrap_err()
                .contains("cancel")
        );
    });
    assert!(start.elapsed() < Duration::from_secs(1));
}
#[cfg(test)]
#[test]
fn ollama_candidates_require_local_weights_and_text_completion() {
    let payload = br#"{"models":[
{"name":"qwen3.5:4b","size":3340000000,"capabilities":["completion","thinking"]},
{"name":"sample:cloud","size":300},
{"name":"remote-alias","size":5300400,"remote_host":"untrusted.invalid"},
{"name":"embeddings","size":300000000,"capabilities":["embedding"]},
{"name":"--bad","size":580000000},
{"name":"model:12b","size":7000000000},
{"name":"weird\nname","size":50000000},
{"name":"tiny-model","size":210000000}
]}"#;
    assert_eq!(
        local_models(payload).unwrap(),
        ["tiny-model", "qwen3.5:4b", "model:12b"]
    );
    assert!(local_models(b"not json").is_err());
}

/// Only offer installed text models. Cloud aliases can also be returned by
/// the loopback server, but should never be selected as a local model.
fn local_models(data: &[u8]) -> Result<Vec<String>, String> {
    const BAD: &str = "Cannot read the local Ollama model list.";
    let json: serde_json::Value = serde_json::from_slice(data).map_err(|_| BAD)?;
    let rows = json["models"].as_array().ok_or(BAD)?;
    let mut candidates = Vec::new();
    for item in rows {
        let (Some(name), Some(size)) = (item["name"].as_str(), item["size"].as_u64()) else {
            continue;
        };
        if size < 1 << 20
            || name.is_empty()
            || name.len() > 250
            || name.starts_with('-')
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-/:".contains(&b))
            || name.to_ascii_lowercase().contains("cloud")
            || !item["remote_model"].is_null()
            || !item["remote_host"].is_null()
            || item["capabilities"]
                .as_array()
                .is_some_and(|caps| !caps.iter().any(|c| c == "completion"))
        {
            continue;
        }
        candidates.push((size, name.to_owned()));
    }
    candidates.sort();
    Ok(candidates.into_iter().map(|(_, model)| model).collect())
}
#[cfg(test)]
#[test]
fn local_model_queries_stay_on_loopback_and_never_put_code_in_argv() {
    let list = ollama_command(false);
    let args: Vec<_> = list.get_args().collect();
    assert_eq!(args[0], "-q");
    assert_eq!(args.last().unwrap(), &"http://127.0.0.1:11434/api/tags");
    let generate = ollama_command(true);
    let args: Vec<_> = generate.get_args().map(|a| a.to_string_lossy()).collect();
    assert!(args.windows(2).any(|s| s == ["--data-binary", "@-"]));
    assert!(args.windows(2).any(|s| s == ["--noproxy", "*"]));
    assert_eq!(args.last().unwrap(), "http://127.0.0.1:11434/api/generate");
}

fn ollama_command(generate: bool) -> Command {
    let mut curl = Command::new("curl");
    curl.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        curl.env("PATH", path);
    }
    // -q must be the first argument to suppress the user's .curlrc.
    curl.args([
        "-q",
        "--silent",
        "--fail",
        "--noproxy",
        "*",
        "--proto",
        "=http",
        "--connect-timeout",
        "2",
    ]);
    if generate {
        curl.args([
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            "http://127.0.0.1:11434/api/generate",
        ]);
    } else {
        curl.arg("http://127.0.0.1:11434/api/tags");
    }
    curl
}
#[cfg(test)]
#[test]
fn ollama_discovery_handles_cancellation_before_spawning() {
    let cancel = AtomicBool::new(true);
    assert!(installed(&cancel).unwrap_err().contains("cancel"));
}

pub fn installed(cancel: &AtomicBool) -> Result<Vec<String>, String> {
    let data = run_limited(
        &mut ollama_command(false),
        &[],
        cancel,
        1 << 20,
        Duration::from_secs(4),
    )
    .map_err(|e| {
        if cancel.load(Ordering::Relaxed) {
            e
        } else {
            "Ollama unavailable. Start Ollama on localhost and install curl.".into()
        }
    })?;
    let models = local_models(&data)?;
    if models.is_empty() {
        return Err("Install a local Ollama text model to generate drafts on this machine.".into());
    }
    Ok(models)
}
