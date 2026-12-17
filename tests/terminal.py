"""Run after cargo build on Unix. Only uses temporary repositories."""
import os
import pty
import select
import signal
import subprocess
import tempfile
import termios
import time
from pathlib import Path

binary = Path("target/debug/github-desktop-tui").resolve()
with tempfile.TemporaryDirectory() as directory:
    repo = Path(directory)
    env = dict(os.environ, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null", TERM="xterm-256color")
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, env=env)

    git("init", "-q", "-b", "main")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.invalid")
    file = repo / "partial"
    file.write_text("base\n")
    git("add", "partial")
    git("commit", "-qm", "initial")

    def session(keys):
        master, slave = pty.openpty()
        termios.tcsetwinsize(slave, (24, 110))
        before = termios.tcgetattr(slave)
        process = subprocess.Popen([binary], stdin=slave, stdout=slave, stderr=slave, cwd=repo, env=env)
        try:
            for key, marker in keys:
                if key == b"resize":
                    termios.tcsetwinsize(slave, (10, 34))
                    process.send_signal(signal.SIGWINCH)
                else:
                    os.write(master, key)
                end = time.monotonic() + 5
                seen = b""
                while marker not in seen:
                    assert time.monotonic() < end, (key, marker)
                    if select.select([master], [], [], 0.1)[0]:
                        seen += os.read(master, 65536)
            os.write(master, b"q")
            assert process.wait(timeout=3) == 0
            assert termios.tcgetattr(slave) == before
            assert b"\x1b[?1049l" in os.read(master, 65536)
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
            os.close(slave)
            os.close(master)

    session([(b"", b"clean")])
    file.write_text("index-only\n")
    git("add", "partial")
    file.write_text("work-only\n")
    def snapshot():
        return (git("rev-parse", "HEAD"), (repo / ".git/index").read_bytes(), file.read_bytes())

    original = snapshot()
    session([(b"", b"work-only"), (b"s", b"base"), (b"r", b"Loading"), (b"resize", b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"d", b"Ctrl-Y"), (b"\x1b", b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"a", b"Ctrl-Y"), (b"\x19", b"Completed")])
    assert git("show", ":partial") == b"work-only\n"
    session([(b"", b"work-only"), (b"c", b"summary"), (b"saved\x13", b"confirm"), (b"\x19", b"Completed")])
    assert git("log", "-1", "--format=%s") == b"saved\n"
    git("config", "desktop.editor", "/bin/true")
    file.write_text("editor-test\n")
    session([(b"", b"editor-test"), (b":edit\r", b"Ctrl-Y"), (b"\x19", b"Completed")])
    session([(b"", b"editor-test"), (b":copy name\r", b"Ctrl-Y"), (b"\x19", b"\x1b]52;c;")])
    session([(b"", b"editor-test"), (b"h", b"saved"), (b"\r", b"Author"), (b"\x1b", b"saved"), (b"\x1b", b"Changes")])
    git("add", "partial")
    hook = repo / ".git/hooks/pre-commit"
    hook.write_text("#!/bin/sh\nexit 1\n")
    hook.chmod(0o755)
    session([(b"", b"editor-test"), (b"c", b"summary"), (b"retry\x13", b"confirm"), (b"\x19", b"failed"), (b"c", b"retry"), (b"\x1b", b"Staged")])
    assert git("log", "-1", "--format=%s") == b"saved\n"

    # Exercise rendering and review flows offline. No real accounts, web
    # browsers or remote writes are involved in this portion of the test.
    commands = repo / ".git" / "test-bin"
    commands.mkdir()
    cli = commands / "gh"
    cli.write_text("""#!/bin/sh
case "$*" in
  "pr list --state open "*)
    printf '17\\ttopic\\tBuild search\\n18\\tfix\\tRepair login\\n' ;;
  "pr view --json number,"*) echo '17 Build search topic main MERGEABLE' ;;
  "pr diff") echo '+examplepatch' ;;
  "pr view 17 --json statusCheckRollup "*) echo 'PENDING PASS FAILURE' ;;
  "run list --limit 50") echo 'testbuild' ;;
  "run view 123 --verbose") echo 'compilejob passed' ;;
  "run rerun 123 --failed") ;;
  "pr view 17 --web"|"issue create --web"|"browse") ;;
  "repo create sample/demo --private --description sample --source=. --remote=github") ;;
  "auth switch --hostname enterprise.invalid --user user") ;;
  *) exit 1 ;;
esac
""")
    cli.chmod(0o755)
    env["PATH"] = str(commands) + os.pathsep + os.environ["PATH"]
    for query, marker in [
        (b"prs 17", b"Build"), (b"prs search", b"Build"),
        (b"prs fix", b"Repair"), (b"prs absent", b"No"),
        (b"pr", b"examplepatch"), (b"checks 17", b"PENDING"),
        (b"runs", b"testbuild"), (b"run 123", b"compilejob"),
    ]:
        session([(b"", b"editor-test"), (b":" + query + b"\r", marker), (b"\x1b", b"Changes")])
    for command in [b"issue-new", b"pr-open 17", b"github", b"publish sample/demo private sample"]:
        session([(b"", b"editor-test"), (b":" + command + b"\r", b"Ctrl-Y"), (b"\x19", b"Completed")])
    session([(b"", b"editor-test"), (b":rerun 123\r", b"Ctrl-Y"),
             (b"\x19", b"compilejob"), (b"\x1b", b"Changes")])
    git("config", "desktop.account", "enterprise.invalid/other")
    session([(b"", b"editor-test"), (b":switch-account enterprise.invalid/user\r", b"Ctrl-Y"), (b"\x19", b"Completed")])
