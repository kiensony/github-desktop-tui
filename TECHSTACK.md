# Technology stack

## Chosen technologies

| Technology | Role | Reason |
| --- | --- | --- |
| Rust | Application logic and executable | Enums can represent Git states explicitly. Ownership gives terminal resources a clear lifetime. |
| Ratatui | Terminal rendering | Draw the file list, patch, and status bar from a single application state. |
| Git CLI | Repository operations | Use the installed Git executable and its existing repository configuration. |

The binary uses Unix paths and processes. Install Git on PATH. Local browsing
works without a network or GitHub account. GitHub commands use gh. Git
transport uses the user's configured Git credentials, separate from gh identity.

## Supporting tools

- Stable Rust, edition 2024, Cargo, rustfmt and Clippy. [Cargo.toml](Cargo.toml)
  selects dependencies and [Cargo.lock](Cargo.lock) records exact versions.
- Ratatui 0.30 with Crossterm 0.29 handles terminal setup, events and drawing.
- Standard library processes, channels and threads handle Git and gh. Patch
  requests and optional background fetches run off the input thread. Manual
  reviews, writes and external tool handoffs run synchronously.
- The image crate decodes bounded PNG, JPEG, GIF and WebP thumbnails.
  The base64 crate encodes terminal clipboard requests.
- TestBackend, tempfile and the Python 3.11+ standard library support tests.
  The Unix pseudo-terminal suite uses the debug binary under target/debug.

## Git read operations

Run these examples from a worktree root in a POSIX shell. Set `selected_file`
to the repository-relative path of a tracked file. The application should
pass each argument directly to Git through Rust.

```sh
git --no-optional-locks status --porcelain=v2 --branch -z --renames --untracked-files=all

selected_file='example.txt'
# Worktree compared with the index
git --literal-pathspecs diff --no-color --no-ext-diff --no-textconv -- "$selected_file"
# Index compared with HEAD
git --literal-pathspecs diff --cached --no-color --no-ext-diff --no-textconv -- "$selected_file"
```

The status output is NUL-delimited and intended for parsing. Preserve both
status columns. For example, `MM` means the index holds a modification and the
working copy has further edits. The two diff commands show different patches.
An untracked file needs its own UI state because a normal tracked-file diff
can be empty.

## Development checks

Check local prerequisites.

```sh
rustc --version
cargo --version
rustfmt --version
cargo clippy --version
git --version
```

Run these from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build
python3 tests/terminal.py
```

Use `cargo run -- /path/to/repo` with a disposable worktree. Check
[Changes](CODEBASE.md#changes-and-navigation) with clean, dirty and partially
staged paths. Verify terminal cleanup, resize and unchanged index after browsing.
The tests use local repositories and synthetic gh responses. Do not use a
personal working copy for mutation tests or publish anything to verify setup.

For documentation-only changes, check relative links, headings, and whitespace.
Use `git diff --check` for tracked edits and check newly created files separately.
