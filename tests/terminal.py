"""Run after cargo build on Unix. Only uses temporary repositories."""
import codecs
import json
import os
import pty
import re
import unicodedata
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
    state = tempfile.TemporaryDirectory()
    env["XDG_STATE_HOME"] = state.name
    env["XDG_CONFIG_HOME"] = state.name
    env.pop("GDT_NO_RECENTS", None)
    env.pop("GDT_NO_MOUSE", None)
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, env=env)

    def mouse(x, y, code=0, release=False):
        """SGR mouse report for a zero-based cell, like Ratatui coordinates."""
        suffix = "m" if release else "M"
        return f"\x1b[<{code};{x+1};{y+1}{suffix}".encode()

    def click(x, y):
        return mouse(x, y) + mouse(x, y, release=True)

    git("init", "-q", "-b", "main")
    git("config", "user.name", "Test")
    git("config", "user.email", "test@example.invalid")
    file = repo / "partial"
    file.write_text("base\n")
    git("add", "partial")
    git("commit", "-qm", "initial")

    def session(keys, cwd=repo, handoffs=0, args=(".",)):
        master, slave = pty.openpty()
        termios.tcsetwinsize(slave, (24, 110))
        before = termios.tcgetattr(slave)
        process = subprocess.Popen([binary, *args], stdin=slave, stdout=slave, stderr=slave, cwd=cwd, env=env)
        # Ratatui redraws only changed cells. An unchanged letter in a
        # marker may not be sent twice. Reconstruct the rows between frames.
        screen = [[" "] * 110 for _ in range(24)]
        decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")
        pending = ""
        capture = []
        x = y = 0
        try:
            for key, marker in keys:
                if key in (b"resize", b"resize-quiet"):
                    termios.tcsetwinsize(slave, (10, 34))
                    if key == b"resize":
                        process.send_signal(signal.SIGWINCH)
                else:
                    os.write(master, key)
                end = time.monotonic() + 5
                seen = b""
                visible = b""
                # Drain each redraw before the next key. In particular an
                # immediate letter following Escape may be read as Alt+letter.
                while (marker not in seen and marker not in visible
                       or select.select([master], [], [], 0.012)[0]):
                    assert time.monotonic() < end, (key, marker)
                    if select.select([master], [], [], 0.1)[0]:
                        chunk = os.read(master, int(env.get("GDT_TEST_READ_SIZE", "65536")))
                        seen += chunk
                        # A PTY read can split a UTF-8 character or a control
                        # sequence, even between the escape and opening '['.
                        data = pending + decoder.decode(chunk)
                        split = re.search(r"\x1b(?:\[[?;\d]*|\][^\x07]*)?\Z", data)
                        pending = data[split.start():] if split else ""
                        if split:
                            data = data[:split.start()]
                        for seq in re.finditer(r"\x1b\[([?;\d]*)([A-Za-z])|\x1b\][^\x07]*\x07|([^\x1b]+)", data):
                            args, cmd, text = seq.groups()
                            if cmd in ("h", "l") and args == "?1006":
                                capture.append(cmd)
                            elif cmd == "H" and ";" in args:
                                y, x = [int(i) - 1 for i in args.split(";")]
                            elif cmd == "J" or (cmd == "h" and args == "?1049"):
                                screen = [[" "] * 110 for _ in range(24)]
                            elif text:
                                for char in text:
                                    if y < 24 and x < 110:
                                        screen[y][x] = char
                                    x += 2 if unicodedata.east_asian_width(char) in "WF" else 1
                        visible = "\n".join("".join(line) for line in screen).encode()
            os.write(master, b"q")
            output = b""
            end = time.monotonic() + 5
            while process.poll() is None or select.select([master], [], [], 0)[0]:
                assert time.monotonic() < end, "terminal did not exit"
                if select.select([master], [], [], 0.02)[0]:
                    output += os.read(master, 65536)
            assert process.returncode == 0
            assert termios.tcgetattr(slave) == before
            assert b"\x1b[?1049l" in output and b"\x1b[?2004l" in output
            if "GDT_NO_MOUSE" in env:
                assert not capture and b"\x1b[?1006h" not in output
            else:
                assert capture == ["h"] + ["l", "h"] * handoffs, capture
                assert b"\x1b[?1006l" in output and b"\x1b[?1000l" in output
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()
            os.close(slave)
            os.close(master)

    # With no argument, even a launch inside Git starts at Welcome until
    # the user has opened a repository. Cancelling the picker saves nothing.
    history = Path(state.name) / "github-desktop-tui" / "repositories"
    palette = Path(env["XDG_CONFIG_HOME"]) / "github-desktop-tui" / "palette.json"
    no_color = env.pop("NO_COLOR", None)
    session([(b"", b"Welcome"), (b"p", b"AI models"), (b"\t3", b"48;2;42;34;58"),
             (b"\x1b", b"Welcome")], args=())
    assert not palette.exists()
    session([(b"", b"Welcome"), (b"p", b"AI models"), (b"\t2", b"48;2;22;43;43"),
             (b"\r", b"Palette saved"), (b"\x1b", b"Welcome")], args=())
    assert json.loads(palette.read_text())["selected"] == "forest"
    session([(b"", b"48;2;22;43;43")], args=())
    # Click the palette tab, preview Dusk and edit its hover color. Neither
    # partial input nor a multiline paste can leave the field or save it.
    session([(b"", b"Welcome"), (b"p", b"AI models"), (click(100, 1), b"Hover highlight"),
             (click(15, 9), b"#1D182A"), (click(64, 17), b"Type or paste"),
             (b"AB\x13", b"Enter six hex digits"),
             (b"\x1b[200~#112233\n\x1b[201~", b"Use #RRGGBB"),
             (b"\x1b[200~#3b506a\x1b[201~", b"#3B506A"), (b"resize", b"#3B506A"),
             (b"\x13", b"Palette saved"), (b"\x1b", b"Welcome")], args=())
    colors = json.loads(palette.read_text())
    assert colors["selected"] == "custom"
    assert colors["custom"][0] == [29, 24, 42] and colors["custom"][6] == [59, 80, 106]
    session([(b"", b"Welcome"), (mouse(2, 0, 35), b"48;2;59;80;106"),
             (b"p\t", b"#3B506A"), (b"e", b"Type or paste"), (b"abcdef", b"#ABCDEF"),
             (b"\x1b", b"#1D182A"), (b"\x1b", b"Welcome")], args=())
    assert json.loads(palette.read_text()) == colors
    env["NO_COLOR"] = "1"
    session([(b"", b"Welcome"), (b"p\t", b"Plain mode"), (b"resize", b"Plain mode"),
             (b"1\r", b"Palette saved"), (b"\x1b", b"Welcome")], args=())
    env.pop("NO_COLOR")
    colors["selected"] = "slate"
    assert json.loads(palette.read_text()) == colors
    assert not palette.with_name("models.json").exists()
    palette.write_text("invalid")
    session([(b"", b"Invalid palette.json"), (b"p\t", b"Hover highlight"),
             (b"2\r", b"Fix the file"), (b"\x1b", b"Invalid palette.json")], args=())
    assert palette.read_text() == "invalid"
    if no_color is not None:
        env["NO_COLOR"] = no_color
    palette.unlink()
    session([(b"", b"Welcome to GitHub Desktop TUI"), (b"o", b"This folder"),
             (b"\x1b", b"Welcome"), (b"resize", b"Clone repository"),
             (b"p", b"AI models"), (b"\x1b", b"Welcome")], args=())
    assert not history.exists()
    session([(b"", b"Welcome"), (b"\x0f", b"This folder"), (b"\r", b"main")], args=())
    with tempfile.TemporaryDirectory(prefix="last opened ") as other:
        subprocess.run(["git", "init", "-q", "-b", "last-project"], cwd=other, env=env, check=True)
        session([(b"", b"main"), (b"o", b"Recent"),
                 (b"\x1b[200~" + os.fsencode(other) + b"\x1b[201~\r", b"last-project")], args=())
        # Resume from a different working tree, with fresh status and patch.
        (Path(other) / "new").write_text("restored preview\n")
        session([(b"", b"restored preview")], args=())
        saved = history.read_bytes()
        env["GDT_NO_RECENTS"] = "1"
        session([(b"", b"Welcome")], args=())
        session([(b"", b"main")], args=(".",))
        env.pop("GDT_NO_RECENTS")
        assert history.read_bytes() == saved
        # An explicit path, including '.', wins over the last project.
        session([(b"", b"main")], args=(".",))
        session([(b"", b"main")], cwd=other, args=())
        session([(b"", b"last-project")], args=(other,))
    # Missing worktrees leave the list intact and allow manual recovery.
    session([(b"", b"Could not reopen"), (b"o", b"Recent"), (b"\x1b", b"Welcome"),
             (b"resize", b"directory."), (click(10, 9), b"Enter opens"), (b"\x1b", b"Welcome")], args=())
    assert history.read_bytes() == saved
    session([(b"", b"Welcome"), (b"o", b"Recent"), (b"\x1b[B\r", b"main")], args=())
    session([(b"", b"clean")])
    env["GDT_NO_MOUSE"] = "1"
    # Even if a relay still reports clicks, the editor must stay closed.
    session([(b"", b"clean"), (click(7, 21) + b"m", b"Ctrl-O"), (b"\x1b", b"Changes")])
    env.pop("GDT_NO_MOUSE")
    # Some PTY relays update the dimensions without forwarding SIGWINCH.
    session([(b"", b"clean"), (b"resize-quiet", b"Changes")])
    session([(b"", b"clean"), (b"]", b"Files 43"), (b"[", b"Files 39"),
             (b"[", b"Files 35"), (b"\\", b"Files 39"), (b"resize", b"Changes"),
             (b"]", b"single pane")])
    session([(b"", b"clean"), (b"-", b"Commit 5"), (b"+", b"Commit 6"),
             (b"c", b"Ctrl-S"), (b"Title\rFirst\rNext\x1b", b"Edit draft"),
             (b"+", b"Next"), (b"\\", b"Files 39"), (b"+", b"Commit 7"),
             (b"resize", b"Changes"), (b"+", b"enlarge")])
    session([(b"", b"F10"), (b"m", b"Open repository"), (b"\r", b"Enter open"), (b"\x1b", b"Changes")])
    session([(b"", b"clean"), (click(2, 0), b"Open repository"),
             (click(9, 0), b"Commit history"), (click(11, 2), b"initial"),
             (b"\x1b", b"Changes"), (click(33, 0), b"Generate with AI"),
             (click(85, 19), b"Tab focus"), (click(103, 0), b"Open repository"),
             (click(7, 2), b"Enter open"), (b"\x1b", b"Changes")])
    session([(b"", b"clean"), (b"resize", b"F10"), (click(6, 0), b"Open repository"),
             (click(8, 0), b"Commit history"), (click(1, 0), b"Open repository"),
             (click(7, 2), b"Enter open"), (b"\x1b", b"Changes")])
    session([(b"", b"clean"), (b"\x1b[21~", b"Ctrl-O"), (b"\x1b[C", b"Commit history"),
             (b"\r", b"initial"), (b"\x1b", b"Changes")])
    with tempfile.TemporaryDirectory(prefix="open folder ") as other:
        subprocess.run(["git", "init", "-q", "-b", "another-branch"], cwd=other, env=env, check=True)
        session([(b"", b"clean"), (b"c", "› Summary".encode()), (b"keep draft\x1b", b"Changes"),
                 (b"\x0f", b"Open repository"),
                 (b"\x1b[200~" + os.fsencode(other) + b"\x1b[201~\r", b"another-branch"),
                 (b"o", b"Recent"), (b"\x1b[B\r", b"main"), (b"c", b"keep draft"),
                 (b"\x1b", b"clean")])
        session([(b"", b"clean"), (click(2, 0), b"Open repository"),
                 (click(8, 2), b"Recent"), (b"typed", b"typed"),
                 (click(10, 5), b"another-branch"), (b"o", b"Recent"),
                 (click(12, 5), b"main"), (b"o", b"Enter open"),
                 (click(3, 23), b"Changes")])
    with tempfile.TemporaryDirectory() as outside:
        session([(b"", b"main"), (b"o", b"Recent"), (b"\r", b"main")], cwd=outside, args=())
        session([(b"", b"No repository"), (b"o", b"Open repository"), (b"\x1b", b"No repository")], cwd=outside)
    # History stays independent of the draft, checked paths, index and worktree.
    with tempfile.TemporaryDirectory() as history_root:
        env["GDT_NO_RECENTS"] = "1"
        work = Path(history_root)
        git("-C", work, "init", "-q", "-b", "main")
        session([(b"", b"h History"), (b"h", b"No commits yet"), (b"\x1b", b"clean")], cwd=work)
        for version in ("old", "new"):
            for name in ("alpha", "beta"):
                (work / name).write_text(f"{version} {name}\n")
            git("-C", work, "add", "--all")
            git("-C", work, "-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                "commit", "-qm", f"{version} revision", "-m", "Detailed explanation")
        (work / "alpha").write_text("in index\n")
        git("-C", work, "add", "alpha")
        (work / "alpha").write_text("working edit\n")
        def browsing_state():
            return (git("-C", work, "rev-parse", "HEAD"), (work / ".git/index").read_bytes(),
                    (work / "alpha").read_bytes(), (work / "beta").read_bytes())

        before = browsing_state()
        session([(b"", b"working edit"), (b" ", b"1 checked"), (b"c", b"Ctrl-S"),
                 (b"keep this draft\x1b", b"1 checked"), (click(28, 2), b"+new alpha"),
                 (b"\r", b"Enter diff"), (b"j", b"+new beta"), (b"\r", b"Home details"),
                 (b"\x1b[H", b"Detailed explanation"), (b"\x1b", b"Enter diff"),
                 (b"\x1b", b"Enter files"), (b"j", b"+old alpha"), (b"h", b"working edit"),
                 (b"h", b"+old alpha"), (b"k", b"+new alpha"), (click(8, 2), b"1 checked"),
                 (b"c", b"keep this draft"), (b"\x1b", b"working edit")], cwd=work)
        session([(b"", b"working edit"), (b"h", b"+new alpha"), (mouse(8, 15, 65), b"+new beta"),
                 (click(8, 7), b"+old alpha"), (click(7, 16), b"+old beta"),
                 (b"resize", b"Home details"), (b"\x1b", b"Enter diff"),
                 (b"k", b"alpha"), (b"\r", b"+old alpha"), (click(4, 2), b"h History"),
                 (click(25, 2), b"Enter files"), (b"\r", b"A alpha"),
                 (b"\r", b"+old alpha"), (b"h", b"1 staged")], cwd=work)
        session([(b"", b"working edit"), (b":history 1\r", b"+old alpha"),
                 (b"\x1b", b"working edit"), (b":history 2\r", b"No matches"),
                 (b"h", b"working edit")], cwd=work)
        assert browsing_state() == before
        env.pop("GDT_NO_RECENTS")
    # A partial commit can include a replacement without its neighboring
    # insertion or a different, already staged file. Both styles use the
    # same checks. Cancelling a review must leave the selection intact.
    with tempfile.TemporaryDirectory() as pick_root:
        work = Path(pick_root)
        env["GDT_NO_RECENTS"] = "1"
        no_color = env.pop("NO_COLOR", None)
        git("-C", work, "init", "-q", "-b", "main")
        git("-C", work, "config", "user.name", "Test")
        git("-C", work, "config", "user.email", "test@example.invalid")
        note = work / "note"
        note.write_text("start\nold text\ntail\n")
        git("-C", work, "add", "note")
        git("-C", work, "commit", "-qm", "base")
        # A keyword in Changes and a type in review keep their syntax colors.
        # Checking the file changes the line number strip, including after Esc.
        source = "start\nreadonly focus: RowIndex\ntail\n"
        note.write_text(source)
        index = (work / ".git/index").read_bytes()
        session([(b"", b"readonly focus"), (b"z", b"38;2;255;143;140"),
                 (b" ", b"48;2;26;64;133"), (b"c", b"Ctrl-S"),
                 (b"focus\x13", b"38;2;196;167;255"), (b"\x1b", b"48;2;26;64;133"),
                 (b"h", b"+old text"), (b"z", b"38;5;2;49m"),
                 (b"h", b"readonly focus")], cwd=work)
        assert note.read_text() == source and index == (work / ".git/index").read_bytes()
        note.write_text("start\nnew text\nextra line\ntail\n")
        (work / "other").write_text("keep staged\n")
        git("-C", work, "add", "other")
        index = (work / ".git/index").read_bytes()
        session([(b"", b"+extra line"), (click(104, 22), b"48;2;70;34;40"),
                 (click(41, 8), b"3 lines"), (click(41, 12), b"2 lines"),
                 (b"c", b"Commit \xe2\x80\xa2 2 lines"), (b"selected\x13", b"Selected lines only"),
                 (b"\x1b", b"2 lines"), (b"resize", b"x Line"),
                 (b"z", b"z  Color"), (b"X", b"[x]"), (b"X", b"[ ]")], cwd=work)
        assert index == (work / ".git/index").read_bytes()
        assert git("-C", work, "log", "-1", "--format=%s") == b"base\n"
        session([(b"", b"+extra line"), (b"x", b"1 line"), (b"jx", b"2 lines"),
                 (b"z", b"48;2;28;56;30"), (b"c", "› Summary".encode()),
                 (b"only replacement\x13", b"Selected lines only"), (b"\x19", b"Completed"),
                 (b"h", b"+new text"), (b"h", b"+extra line")], cwd=work)
        assert git("-C", work, "show", "HEAD:note") == b"start\nnew text\ntail\n"
        assert git("-C", work, "diff", "--cached", "--name-only") == b"other\n"
        assert note.read_text() == "start\nnew text\nextra line\ntail\n"
        if no_color is not None:
            env["NO_COLOR"] = no_color
        env.pop("GDT_NO_RECENTS")
    file.write_text("index-only\n")
    git("add", "partial")
    file.write_text("work-only\n")
    def snapshot():
        return (git("rev-parse", "HEAD"), (repo / ".git/index").read_bytes(), file.read_bytes())

    original = snapshot()
    # The commit panel sits below the file list, independent of the patch width.
    session([(b"", b"work-only"), (b"c", b"Ctrl-S"),
             (b"Title\rOne\rTwo\rThird row\x1b", b"Edit draft"),
             (mouse(36, 16), b"Commit 6"), (mouse(50, 14, 32), b"Commit 8"),
             (mouse(50, 14, release=True), b"Third row"),
             (click(21, 20), "› Description".encode()), (b"\x1b", b"Edit draft"),
             (mouse(36, 15), b"Commit 8"), (mouse(12, 23, 32), b"Commit 5"),
             (mouse(12, 23, release=True), b"Tab focus"), (click(7, 22), b"Ctrl-S"),
             (b"\x1b", b"Edit draft")])
    assert snapshot() == original
    session([(b"", b"work-only"), (click(7, 21), b"Ctrl-S"),
             (b"one two", b"one two"), (click(5, 4) + b"more ", b"one more two"),
             (click(3, 23), b"Edit draft")])
    assert snapshot() == original
    session([(b"", b"work-only"), (click(96, 23), b"Filter"), (b"missing", b"missing"),
             (click(104, 23), b"No matches"), (click(7, 4), b"work-only"),
             (b"f", b"Find"), (click(89, 23), b"Tab focus"),
             (b":discard", b"discard"), (click(89, 23), b"Tab focus")])
    assert snapshot() == original
    session([(b"", b"work-only"), (click(44, 22), b"Split needs 74 cols"),
             (b"[", b"v Unified"), (click(39, 22), b"v Split"),
             (click(39, 22), b"New"),
             (mouse(72, 9), b"Old 38"), (mouse(82, 9, 32), b"Old 47"),
             (mouse(11, 9, 32), b"Old 28"), (mouse(76, 9, 32), b"Old 42"),
             (mouse(76, 9, release=True), b"Tab focus"),
             (mouse(35, 10), b"Files 35"), (mouse(35, 10, release=True), b"Tab focus"),
             (mouse(77, 9), b"Old 42"), (mouse(77, 9, release=True), b"Tab focus"),
             (b"}", b"Old 46"), (b"{", b"Old 42"), (b"\\", b"Files 39"),
             (b"[", b"Files 35"), (mouse(73, 9), b"Old 38"),
             (mouse(73, 9, release=True), b"Tab focus")])
    assert snapshot() == original
    with tempfile.TemporaryDirectory(dir=repo) as many:
        for i in range(24):
            (Path(many) / f"row-{i:02}").write_text(f"body-{i:02}\n")
        session([(b"", b"work-only"), (mouse(16, 6, 65), b"body-02"),
                 (mouse(16, 6, 64), b"work-only"), (click(16, 5), b"body-00"),
                 (click(3, 6), b"body-01"), (click(3, 6), b"0 checked"),
                 (click(4, 3), b"25 checked"), (click(2, 3), b"0 checked"),
                 (b"\x1b[F", b"body-23"), (click(18, 4), b"body-12"),
                 (click(3, 5), b"body-13"), (click(3, 5), b"0 checked"),
                 (b"resize", b"Changes"), (click(14, 4), b"Unstaged"),
                 (click(4, 8), b"Files")])
    assert snapshot() == original
    session([(b"", b"work-only"), (click(43, 3), b"index-only"),
             (click(41, 3), b"work-only"), (click(2, 0), b"Open repository"),
             (click(3, 13), b"Tab focus"), (click(2, 4), b"1 checked")])
    assert snapshot() == original
    # Both borders at x=38 and x=39 are handles. Clamp without losing the
    # grabbed column, then ignore unpressed movement and drags after release.
    session([(b"", b"work-only"), (mouse(38, 8), b"Files 39"),
             (mouse(51, 7, 32), b"Files 52"), (mouse(109, 7, 32), b"Files 78"),
             (mouse(0, 7, 32), b"Files 27"), (mouse(42, 7, 32), b"Files 43"),
             (mouse(42, 7, release=True), b"Tab focus"),
             (mouse(70, 8, 32) + mouse(43, 12), b"Files 43"),
             (mouse(55, 8, 32), b"Files 55"), (mouse(55, 8, release=True), b"Tab focus"),
             (b"]", b"Files 59"), (click(8, 0), b"Reset pane sizes"),
             (click(11, 9), b"Files 39")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"c", "› Summary".encode()),
             (b"\x1b[200~title\r\n\r\npastebody\x19\x1b[201~", b"pastebody"),
             (b"\x1b", b"Unstaged")])
    session([(b"", b"work-only"), (b"s", b"base"), (b"r", b"Loading"), (b"resize", b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"d", b"Ctrl-Y"), (b"\x1b", b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"d", b"Ctrl-Y"), (mouse(103, 23), b"confirm"),
             (b"resize-quiet", b"enlarge terminal"),
             (mouse(103, 23, release=True) + click(2, 9), b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"d", b"Ctrl-Y"),
             (mouse(103, 23) + mouse(76, 22, 32) + mouse(103, 23, release=True) + click(3, 23),
              b"Changes")])
    assert snapshot() == original
    session([(b"", b"work-only"), (b"a", b"Ctrl-Y"), (b"\x19", b"Completed")])
    assert git("show", ":partial") == b"work-only\n"
    session([(b"", b"work-only"), (b"c", "› Summary".encode()),
             (b"save\t", "› Description".encode()), (b"First\rSecond", b"Second"),
             (b"\x1b[Zd", b"saved"), (b"\x13", b"confirm"), (b"\x19", b"Completed")])
    assert git("log", "-1", "--format=%B").rstrip() == b"saved\n\nFirst\nSecond"
    session([(b"", b"clean"), (b"C", b"Second"), (click(10, 4), "› Summary".encode()),
             (click(1, 7) + b"New ", b"New First"), (b"resize", b"Description"),
             (b"\x1b", b"clean")])
    assert git("log", "-1", "--format=%B").rstrip() == b"saved\n\nFirst\nSecond"
    git("config", "desktop.editor", "/bin/true")
    file.write_text("editor-test\n")
    session([(b"", b"editor-test"), (b":edit\r", b"Ctrl-Y"), (b"\x19", b"Completed")], handoffs=1)
    session([(b"", b"editor-test"), (b":copy name\r", b"Ctrl-Y"), (b"\x19", b"\x1b]52;c;")])
    session([(b"", b"editor-test"), (b"h", b"saved"), (b"\r", b"Author"), (b"\x1b", b"saved"), (b"\x1b", b"Changes")])
    session([(b"", b"editor-test"), (click(8, 0), b"Commit history"),
             (click(11, 2), b"saved"), (click(8, 5), b"Author"),
             (click(3, 23), b"initial"), (click(3, 23), b"Changes")])
    git("add", "partial")
    hook = repo / ".git/hooks/pre-commit"
    hook.write_text("#!/bin/sh\nexit 1\n")
    hook.chmod(0o755)
    session([(b"", b"editor-test"), (b"c", "› Summary".encode()), (b"retry\x13", b"confirm"), (b"\x19", b"failed"), (b"c", b"retry"), (b"\x1b", b"Staged")])
    assert git("log", "-1", "--format=%s") == b"saved\n"

    # Exercise rendering and review flows offline. No real accounts, web
    # browsers or remote writes are involved in this portion of the test.
    commands = repo / ".git" / "test-bin"
    commands.mkdir()
    cli = commands / "gh"
    cli.write_text("""#!/bin/sh
case "$*" in
  "help copilot") echo 'Runs the GitHub Copilot CLI via gh copilot' ;;
  "copilot -- "*)
      test -f changes.txt && grep -q '+editor-test' changes.txt || exit 3
      echo 'Generate sample change' ;;
  "repo list --limit 200 --json nameWithOwner --jq .[].nameWithOwner")
    test -z "$GH_TOKEN$GH_ENTERPRISE_TOKEN" || exit 2
    case "$GH_HOST" in
      github.com) echo demo/test-project ;;
      enterprise.invalid) echo team/enterprise-project ;;
      *) exit 1 ;;
    esac ;;
  "repo clone demo/test-project "*)
    test "$GH_HOST" = "github.com" && git init -q -b cloned-default "$4" ;;
  "repo clone team/enterprise-project "*)
    test "$GH_HOST" = enterprise.invalid && test -z "$GH_TOKEN$GH_ENTERPRISE_TOKEN" &&
      git init -q -b enterprise-default "$4" ;;
  "repo clone https://github.com/demo/slow.git "*)
    test -z "$GH_HOST$GH_TOKEN" || exit 2
    printf 'Receiving objects 42%%\\r' >&2
    exec sleep 15 ;;
  "auth status --help") echo '--no-refresh' ;;
  "auth status --no-refresh")
      printf '  ✓ Logged in to github.com account demo-user (keyring)\\n  - Active account: true\\n  - Token: OMIT\\n' >&2
      printf '  ✓ Logged in to enterprise.invalid account team-user (keyring)\\n  - Active account: true\\n' >&2 ;;
  "auth login --hostname github.com --web") test -t 0 && test -z "$GH_TOKEN" ;;
  "auth switch --hostname github.com --user demo-user") ;;
  "auth logout --help") echo '--no-revoke' ;;
  "auth logout --hostname github.com --user demo-user --no-revoke") ;;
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
  "auth login --hostname enterprise.invalid --web") test -t 0 ;;
  "pr checkout 17 --branch pr-17") git switch -qc pr-17 ;;
  "pr checkout 18 --branch pr-18") git switch -qc pr-18 ;;
  *) exit 1 ;;
esac
""")
    cli.chmod(0o755)
    local_ai = commands / "curl"
    local_ai.write_text("""#!/bin/sh
case "$*" in
  *api/tags)
    echo '{"models":[{"name":"demo:1b","size":18000000},{"name":"slow:1b","size":19000000}]}' ;;
  *api/generate)
    request=$(cat)
    case "$request" in
      *slow:1b*) sleep 30 ;;
      *demo:1b*editor-test*) echo '{"done":true,"response":"Local test draft"}' ;;
      *) exit 2 ;;
    esac ;;
  *https://example.invalid/v1/chat/completions)
    request=$(cat)
    case "$request" in
      *"old draft"*) exit 2 ;;
      *"Bearer test-value"*editor-test*demo/custom*)
         printf '%s\\n200' '{"choices":[{"message":{"content":"Custom review draft"},"finish_reason":"stop"}]}' ;;
      *) exit 2 ;;
    esac ;;
  *) exit 2 ;;
esac
""")
    local_ai.chmod(0o755)
    env["PATH"] = str(commands) + os.pathsep + os.environ["PATH"]
    before_ai = snapshot()
    config = Path(env["XDG_CONFIG_HOME"]) / "github-desktop-tui" / "models.json"
    config.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as outside:
        session([(b"", b"No repository"), (click(3, 0), b"Preferences"),
                 (click(9, 8), b"AI models"), (click(7, 2), b"Model ID"),
                 (b"demo:1b", b"demo:1b"), (click(17, 23), b"Model saved as default"),
                 (click(2, 23), b"No repository")], cwd=outside)
    saved = json.loads(config.read_text())
    assert saved["saved"][0]["id"] == "demo:1b" and saved["preferred"] == 0
    session([(b"", b"AI draft"), (b"p", b"demo:1b"), (b"\x1b", b"Changes"),
             (b":preferences\r", b"AI models"), (b"\x1b", b"Changes"),
             (b":settings\r", b"desktop.appearance"), (b"p", b"AI models"),
             (b"\x1b", b"desktop.appearance"), (b"\x1b", b"Changes")])
    session([(b"", b"AI draft"), (b"g", b"Default"), (b"\r", b"127.0.0.1:11434"),
             (b"\x19", b"Local test draft"), (b"\x1b", b"Edit draft")])
    assert before_ai == snapshot()
    config.unlink()
    env["GDT_DEMO_KEY"] = "test-value"
    session([(b"", b"Changes"), (b"p", b"AI models"), (b"a", b"Model ID"),
             (b"demo/custom", b"demo/custom"),
             (b"\thttp://example.invalid/v1\x13", b"HTTP is only allowed on loopback"),
             (b"\x15https://example.invalid/v1", b"https://example.invalid"),
             (b"\tGDT_DEMO_KEY", b"GDT_DEMO_KEY"), (b"\x13", b"Model saved as default"),
             (b"\x1b", b"Changes")])
    saved = json.loads(config.read_text())
    assert saved == {"preferred": 0, "saved": [{
        "id": "demo/custom", "endpoint": "https://example.invalid/v1/chat/completions",
        "key_env": "GDT_DEMO_KEY"}]}
    session([(b"", b"Changes"), (b"c", b"Ctrl-G"), (b"old draft\x07", b"demo/custom"),
             (click(15, 23), b"AI models"), (b"\x1b", b"Generate commit message"),
             (b"\r", b"Ctrl-Y send"), (b"\x19", b"Custom review draft"),
             (b"\x1a", b"old draft"), (b"\x1b", b"Edit draft")])
    del env["GDT_DEMO_KEY"]
    session([(b"", b"Changes"), (b":ai saved 1\r", b"Ctrl-Y send"),
             (b"\x19", b"Set GDT_DEMO_KEY")])
    session([(b"", b"Changes"), (b":models\r", b"demo/custom"), (b"e", b"Edit model"),
             (b"\x15different\x13", b"Model updated"), (b"d", b"Remove different?"),
             (b"\x1b", b"AI models"), (mouse(9, 5, 64), b"Enter Automatic"),
             (mouse(9, 4, 65), b"Set default"), (b"d", b"Remove different?"),
             (b"\x19", b"Model removed"), (b"\x1b", b"Changes")])
    assert json.loads(config.read_text()) == {"saved": [], "preferred": None}
    session([(b"", b"Changes"), (b"g", b"demo:1b"), (b"j", b"Local Ollama server"),
             (click(32, 23), b"Model ID"), (b"\x13", b"Model saved as default"),
             (b"\x1b", b"Generate commit message"), (b"\x1b", b"Changes")])
    assert json.loads(config.read_text())["saved"] == [{"id": "demo:1b", "endpoint": "", "key_env": ""}]
    assert before_ai == snapshot()
    config.unlink()
    session([(b"", b"AI draft"), (click(23, 21), b"demo:1b"),
             (click(11, 4), b"Ctrl-Y send"), (click(101, 23), b"Local test draft"),
             (click(3, 23), b"Edit draft"), (click(19, 21), b"demo:1b"),
             (click(11, 5), b"Ctrl-Y send"), (click(101, 23), b"Generating AI"),
             (click(2, 23), b"cancelled")])
    assert before_ai == snapshot()
    session([(b"", b"Write message"), (click(22, 18), b"Full files"),
             (click(21, 18), b"Staged only"), (click(5, 20), "› Description".encode()),
             (b"example body\x1b", b"Edit draft"), (click(5, 19), "› Summary".encode()),
             (b"example title\x1b", b"example body"), (click(10, 21), b"Ctrl-S"),
             (b"\x1b", b"Edit draft"), (click(19, 21), b"demo:1b"),
             (b"\x1b", b"Edit draft")])
    session([(b"", b"Changes"), (mouse(38, 7) + mouse(26, 7, 32), b"Files 27"),
             (mouse(26, 7, release=True), b"Tab focus"), (click(15, 21), b"demo:1b"),
             (b"\x1b", b"Changes"), (click(6, 21), b"Ctrl-G"), (b"\x1b", b"Changes")])
    session([(b"", b"Changes"), (b"c", b"Ctrl-G"), (b"original\x07", b"GitHub Copilot"),
             (b"\r", b"Ctrl-Y send"), (b"\x19", b"Generate sample change"),
             (b"\x1a", b"original"), (b"\x1b", b"Changes")])
    session([(b"", b"Changes"), (b" ", b"1 checked"), (b"g", b"demo:1b"),
             (b"j\r", b"Ctrl-Y send"), (b"\x19", b"Local test draft"),
             (b" edited\x13", b"Local test draft edited"), (b"\x1b", b"Changes")])
    session([(b"", b"Changes"), (b":ai ollama slow:1b\r", b"Ctrl-Y send"),
             (b"\x19", b"Generating AI draft"), (b"\x1b", b"cancelled")])
    assert before_ai == snapshot()
    with tempfile.TemporaryDirectory() as outside:
        session([(b"", b"No repository"), (click(2, 0), b"Clone repository"),
                 (click(8, 3), b"GitHub Enterprise"), (click(32, 8), b"demo/test-project"),
                 (click(20, 5), b"New folder"), (click(82, 9), b"Use this folder"),
                 (click(26, 6), b"Clone destination"),
                 (click(29, 18), b"Ctrl-Y clone"), (click(103, 23), b"cloned-default")],
                cwd=outside)
        assert (Path(outside) / "test-project" / ".git").is_dir()
        session([(b"", b"No repository"), (b"m", b"Ctrl-O"), (b"j\r", b"GitHub Enterprise"),
                 (b"\r", b"demo/test-project"), (b"\r", b"New folder"), (b"new folder\r", b"Ctrl-Y clone"),
                 (b"\x19", b"cloned-default")], cwd=outside)
        assert (Path(outside) / "new folder" / ".git").is_dir()
        session([(b"", b"No repository"), (b"l", b"GitHub Enterprise"), (b"1", b"demo/test-project"),
                 (b"\r", b"New folder"), (b"\x15new folder\r", b"occupied"), (b"\x1b", b"Search"),
                 (b"\x1b", b"GitHub Enterprise"), (b"\x1b", b"No repository")], cwd=outside)
        # Use a real local Git transport and choose a different parent folder.
        parent = Path(outside) / "project group"
        parent.mkdir()
        missing = (Path(outside) / "missing source").as_uri().encode()
        session([(b"", b"No repository"), (b"l", b"GitHub Enterprise"), (click(32, 11), b"Repository URL"),
                 (b"\x1b[200~https://user@code.invalid/repo\x1b[201~", b"without credentials"),
                 (b"\x1b[200~" + missing + b"\x1b[201~\r", b"Clone destination"),
                 (b"missing copy\r", b"Ctrl-Y clone"), (b"\x19", b"Clone failed"),
                 (b"\x1b", b"Repository URL"),
                 (b"\x15\x1b[200~" + repo.as_uri().encode() + b"\x1b[201~\r", b"Clone destination"),
                 (b"local copy\x0f", b"Choose parent folder"), (b"project group\r", b"Use this folder"),
                 (b"\r", b"Clone destination"), (b"\r", b"Ctrl-Y clone"), (b"\x19", b"Changes")], cwd=outside)
        local = parent / "local copy"
        assert (local / ".git").is_dir()
        assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=local, env=env) == git("rev-parse", "HEAD")
        # The selected Enterprise host binds both the list and the reviewed clone.
        env["GH_ENTERPRISE_TOKEN"] = "synthetic-override"
        checkout = parent / "enterprise copy"
        session([(b"", b"No repository"), (b"l", b"GitHub Enterprise"), (click(32, 14), b"enterprise.invalid"),
                 (b"\r", b"team/enterprise-project"), (b"\r", b"Clone destination"),
                 (b"\t", b"Choose parent folder"), (b"\x1b", b"New folder"),
                 (b"\x1b[200~" + os.fsencode(checkout) + b"\x1b[201~\r", b"enterprise.invalid/team/enterprise-project"),
                 (b"\x19", b"enterprise-default")], cwd=outside)
        assert (checkout / ".git").is_dir()
        env.pop("GH_ENTERPRISE_TOKEN")
        session([(b"", b"enterprise-default")], cwd=outside, args=())
        # A custom host can use an explicit repository when listing fails.
        session([(b"", b"No repository"), (b"l3", b"Hostname"),
                 (b"manual.invalid\r", b"Cannot list"), (b"team/kit\r", b"manual.invalid/team/kit"),
                 (b"\t", b"Use this folder"), (b"missing folder\r", b"Folder not found"),
                 (b"\x1b", b"Clone destination"), (b"\x1b", b"Search"),
                 (b"\x1b", b"Hostname"), (b"\x1b", b"GitHub account"), (b"\x1b", b"No repository")],
                cwd=outside)
        # Cancel an active URL clone and keep the last opened worktree.
        session([(b"", b"No repository"), (b"l2", b"Repository URL"),
                 (b"https://github.com/demo/slow.git\r", b"Clone destination"),
                 (b"\r", b"Ctrl-Y clone"), (b"\x19", b"phase 42%"), (b"\x1b", b"Clone cancelled"),
                 (b"\x1b", b"Repository URL"), (b"\x1b", b"GitHub account"), (b"\x1b", b"No repository")],
                cwd=outside)
        session([(b"", b"enterprise-default")], cwd=outside, args=())
        assert not (Path(outside) / "slow").exists()
        # Scroll both ends of a long review. Confirming after a resize to
        # 34 columns is disabled, and backing out must leave no destination.
        long_url = b"file:///tmp/" + b"long/" * 630 + b"kit.git"
        session([(b"", b"No repository"), (b"l2", b"Repository URL"),
                 (b"\x1b[200~" + long_url + b"\x1b[201~\r", b"Clone destination"),
                 (b"cancelled copy\r", b"Ctrl-Y clone"), (b"\x1b[F", b"cancelled copy"),
                 (b"\x1b[H", b"file:///tmp"), (b"resize", b"Enlarge"),
                 (b"\x19\x1b", b"Clone destination"), (b"\x1b", b"Repository URL"),
                 (b"\x1b", b"GitHub Enterprise"), (b"\x1b", b"No repository")], cwd=outside)
        assert not (Path(outside) / "cancelled copy").exists()
        env["GH_TOKEN"] = "synthetic-override"
        session([(b"", b"No repository"), (b"A", b"demo-user"), (b"\r", b"Ctrl-Y"),
                 (b"\x19", b"Account updated"), (b"\x1b", b"No repository")], cwd=outside, handoffs=1)
        env.pop("GH_TOKEN")
    session([(b"", b"Changes"), (b"A", b"demo-user"), (b"jjd", b"Sign out of github.com/demo-user"),
             (b"\x1b", b"Active"), (b"s", b"Switch to github.com/demo-user"), (b"\x19", b"Account updated"),
             (b"\x1b", b"Changes")])
    session([(b"", b"Changes"), (b"A", b"demo-user"), (b"jjd", b"Ctrl-Y"),
             (b"\x19", b"Account updated"), (b"\x1b", b"Changes")])
    session([(b"", b"Changes"), (click(43, 0), b"GitHub accounts"),
             (click(48, 2), b"demo-user"), (click(10, 4), b"@demo-user"),
             (click(13, 23), b"Switch to github.com/demo-user"),
             (click(2, 23), b"Sign in"), (click(8, 3), b"Enterprise hostname"),
             (click(3, 23), b"Sign in"), (click(9, 2), b"browser"),
             (click(103, 23), b"Account updated"), (click(3, 23), b"Changes")], handoffs=1)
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
    session([(b"", b"editor-test"), (b":login enterprise.invalid\r", b"Review"), (b"\x19", b"Completed")], handoffs=1)
    git("config", "--unset", "desktop.account")
    hook.unlink()
    git("commit", "-qm", "prepare checkout")
    session([(b"", b"clean"), (b":pr-checkout 17\r", b"Review"), (b"\x19", b"Completed")])
    assert git("branch", "--show-current") == b"pr-17\n"
    with tempfile.TemporaryDirectory() as outside:
        destination = Path(outside) / "linked"
        session([(b"", b"clean"), (f":worktree-pr 18 {destination}\r".encode(), b"Review"), (b"\x19", b"Completed")])
        assert git("branch", "--show-current") == b"pr-17\n"
        assert subprocess.check_output(["git", "branch", "--show-current"], cwd=destination, env=env) == b"pr-18\n"

    # A checked untracked path must not sweep up an unrelated staged edit.
    file.write_text("queued\n")
    git("add", "partial")
    (repo / "chosen").write_text("only this\n")
    session([(b"", b"Changes"), (b"/chosen\r", b"only this"), (b" ", b"1 checked"),
             (b"c", "› Summary".encode()), (b"checked commit\x13", b"Checked changes"),
             (b"\x19", b"Completed")])
    assert git("diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD") == b"chosen\n"
    assert git("diff", "--cached", "--name-only") == b"partial\n"

    git("config", "desktop.confirm", "twice")
    (repo / "by-mouse").write_text("controlled change\n")
    session([(b"", b"Changes"), (click(3, 5), b"1 checked"), (click(6, 19), b"Ctrl-S"),
             (b"mouse commit", b"mouse commit"), (click(5, 7) + b"details", b"details"),
             (click(18, 23), b"Checked changes"),
             (click(18, 23) + click(103, 23), b"again to confirm"),
             (click(103, 23), b"Completed")])
    assert git("log", "-1", "--format=%B").rstrip() == b"mouse commit\n\ndetails"
    assert git("diff-tree", "--no-commit-id", "--name-only", "-r", "HEAD") == b"by-mouse\n"
    assert git("diff", "--cached", "--name-only") == b"partial\n"
