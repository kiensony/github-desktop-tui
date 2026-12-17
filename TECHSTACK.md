# Technology stack

## Chosen technologies

| Technology | Role | Reason |
| --- | --- | --- |
| Rust | Application logic and executable | Enums can represent Git states explicitly. Ownership gives terminal resources a clear lifetime. |
| Ratatui | Terminal rendering | Draw the file list, patch, and status bar from a single application state. |
| Git CLI | Repository operations | Use the installed Git executable and its existing repository configuration. |

The installed application will need `git` on `PATH`.
Local inspection should work without the GitHub CLI, an API
token, or a configured remote.

## Proposed supporting tools

- Use stable Rust with Cargo, rustfmt, and Clippy. Start with the 2024 edition.
  Commit `Cargo.lock` when the binary package is created.
- Use Crossterm for keyboard and resize events and terminal mode management.
  Choose a version compatible with the selected Ratatui backend.
- Start with `std::process::Command` and a worker thread with channels so slow
  Git operations leave the input loop responsive.
- Use Ratatui's `TestBackend` for screen tests and `tempfile` as a development
  dependency for isolated Git fixtures.

No dependency versions are pinned yet. Record the actual dependencies in
`Cargo.toml` when scaffolding the application.

## Git read operations

Run these examples from a worktree root in a POSIX shell. Set `selected_file`
to the repository-relative path of a tracked file. The application should
pass each argument directly to Git through Rust.

```sh
git --no-optional-locks status --porcelain=v2 --branch -z --untracked-files=normal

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

Check local prerequisites before scaffolding the application.

```sh
rustc --version
cargo --version
rustfmt --version
cargo clippy --version
git --version
```

**After the Cargo package exists**, run these from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cargo build
```

Once the proposed path argument is implemented, use `cargo run -- /path/to/repo`
with a disposable worktree. Check the [first milestone](CODEBASE.md#proposed-first-milestone)
and confirm that quitting restores the terminal.

For documentation-only changes, check relative links, headings, and whitespace.
Use `git diff --check` for tracked edits and check newly created files separately.
