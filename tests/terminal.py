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
