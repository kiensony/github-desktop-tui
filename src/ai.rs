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
pub fn run_limited(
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
