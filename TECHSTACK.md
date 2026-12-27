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
  Ratatui's `unstable-rendered-line-info` feature measures wrapped rows for
  mouse targets. The unicode-segmentation crate maps draft graphemes to
  terminal cells and UTF-8 byte offsets.
- The app enables mouse reporting and bracketed paste while it owns the
  terminal. Use `GDT_NO_MOUSE=1` to keep native text selection or work
  around a terminal that mishandles mouse reports.
- Standard library processes, channels and threads handle Git and gh.
  Patches, background fetches, account and repository lists, cloning, model
  discovery and AI drafts use workers. Reviews, ordinary writes and external
  tool handoffs run synchronously.
- tempfile creates private preview indexes, Copilot workspaces and atomic
  preference replacements. rustix provides Unix file flags and signals
  worker process groups. serde and serde_json handle color settings, model
  preferences and API payloads. The url crate parses API destinations and
  clone addresses.
- The image crate decodes bounded PNG, JPEG, GIF and WebP thumbnails.
  The base64 crate encodes terminal clipboard requests.
- TestBackend and the Python 3.11+ standard library support tests.
  The Unix pseudo-terminal suite uses the debug binary under target/debug.

## Optional integrations

- GitHub features use the installed GitHub CLI. Accounts reads names from
  [gh auth status](https://cli.github.com/manual/gh_auth_status) on demand.
  Browser login temporarily hands the terminal to gh. Local sign-out checks
  [gh auth logout](https://cli.github.com/manual/gh_auth_logout) for
  `--no-revoke` or the older local-only behavior.
- The [clone dialog](COMMANDS.md#clone-repository) uses `gh repo list` and
  `gh repo clone` with the selected host for GitHub accounts and Enterprise.
  The URL option routes github.com, its subdomains and hosts under ghe.com
  through gh. Other HTTPS and SSH addresses and local file URLs use Git.
  Use the Enterprise option for a custom hostname with a saved gh account.
  The cancellable worker checks that the reviewed path is still unused.
- [gh copilot](https://cli.github.com/manual/gh_copilot) runs with a private
  working directory, a temporary `COPILOT_HOME`, a text attachment and
  [CLI restrictions](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference)
  on tools, instructions, logs and session syncing. The TUI checks help
  locally before offering the command. No provider receives a patch unless
  the user confirms a dedicated request.
- Native Ollama uses curl with its configuration and proxies disabled. The fixed
  loopback service supplies [Ollama models](https://docs.ollama.com/api/tags)
  and [generation](https://docs.ollama.com/api/generate). Model discovery
  excludes cloud tags and remote aliases. The worker checks installation
  again before sending a patch.
- Custom models use non-streaming [Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create/)
  with an optional bearer key. A host alone expands to `/v1/chat/completions`.
  A base path gets `/chat/completions` unless already present. HTTP is limited
  to loopback. curl reads the body and authorization header on standard input,
  ignores user configuration and proxies, and follows no redirects.
- [Model preferences](README.md#add-a-model) use a private mode-0600 file
  under the XDG configuration directory or `~/.config`. Reads are limited to
  128 KiB. The writer locks the directory and checks for intervening changes
  before replacing the file. Only the key variable name is saved.
- [Color palettes](README.md#choose-a-color-palette) use a separate
  `palette.json` in the same directory with the same private write rules.
  The reader accepts up to 4 KiB from a regular file and rejects symlinks.
  A missing file selects Slate. An invalid file remains untouched.
- The last 32 repository paths are stored as NUL-separated Unix paths in a
  mode-0600 file in the XDG state directory. A launch without a path tries
  the first entry. Set `GDT_NO_RECENTS=1` to disable disk history and
  automatic reopening. No draft content or credentials are saved there.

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

For manual checks, set `XDG_STATE_HOME` to an empty temporary directory.
Use a separate empty temporary `XDG_CONFIG_HOME` for preferences.
Start `cargo run --locked` without a path. From Welcome, press o and open
a disposable worktree. Quit, restart with the same state directory and
verify the repository, branch and fresh patch. Try an explicit path to a
second worktree and check that it opens on the next restart. With
`GDT_NO_RECENTS=1`, verify that Welcome appears and history stays unchanged.

From Welcome, press p then Tab. Preview Forest, press Esc and verify
that no palette file appeared. Reopen, select Paper, edit a color with e
and paste a value such as `#155E75`. Try an incomplete value and Ctrl-S,
then correct it, save and restart. Check hover, selection, field scrolling
and cancellation at 110×24 and 34×10. With `NO_COLOR=1` and no repository
appearance override, check plain hover and the saved hex values. Open two
instances and verify that the second writer sees a stale save warning.

Press l and check the three [clone sources](COMMANDS.md#clone-repository).
Use the terminal suite's simulated gh for the account and Enterprise cases.
For a manual local transfer, use a file URL for a disposable source. Try
typing a path, cancelling Browse, choosing a different parent and entering
an occupied path. Verify that cancelling leaves the current project open,
and that a completed clone opens on the next launch. Check the review at
34×10 and verify that confirmation requires at least 40×8.

Use `cargo run -- /path/to/repo` with a disposable worktree. Check
[Changes](CODEBASE.md#changes-and-navigation) with clean, dirty and partially
staged paths. Verify terminal cleanup, resize and unchanged index after browsing.
In a terminal with mouse reporting, click a file and its checkbox, scroll
the patch and drag the file and patch dividers. Try a wide split diff, narrow the window
below 78 columns, then widen it again. Check that a press on Confirm followed
by dragging away or resizing cannot approve a review.

With color enabled, press z in Changes, History and commit review. In
Color, compare the same keyword, type and comment on charcoal context,
green additions and red removals. Check that wrapping and panning keep the
syntax colors. In Changes, check an edit and look for a blue strip behind
its line number. Press z again to restore Git diff. Check a replacement
in a disposable text file, leaving one more line unchecked and a separate
file staged. Try the line and hunk boxes,
x and X, split view and 34×10. Cancel the first review and compare the
index and worktree to their originals. Confirm the second review at a
larger size. Verify the committed content, remaining index and working file.

Open Summary and Description from the Changes sidebar. Switch fields with
Tab and Shift-Tab, then try Enter in each. Check that Backspace at the
start of Description keeps the summary intact. Resize to 34×10 and verify
the focus marker and caret. Escape keeps the draft. Reopen it, review and
confirm in a larger window. Check `git log -1 --format=%B` for a blank
line between the summary and body. Open an amend and cancel it.

With a long summary and multiline description, drag ▲▼ up to reveal
more text. Drag it down to the smallest height and check the draft and
AI buttons. Try + and - in Changes. Shrink the terminal to 34×16, restore
the previous window size and check the panel height. Press `\` to restore
all three pane sizes. Check that the draft, index and working edits survive.

In a disposable repository with several commits, press h or click History.
Move between commits and files and verify the selected diff against the
committed versions. Press Enter on a file and Home for details. At 34×10
check that Enter reveals the first edit. Return with h and check that HEAD,
the index, working files, draft and checked paths are unchanged.

The tests use local repositories and synthetic gh and curl responses. Do not use a
personal working copy for mutation tests or publish anything to verify setup.

To stress terminal output handling, use
`GDT_TEST_READ_SIZE=7 python3 tests/terminal.py`. Check the optimized binary
with `cargo build --locked --offline --release` when dependencies are cached.
For AI smoke tests, use only synthetic files in a disposable repository.
Set XDG_CONFIG_HOME to a temporary directory. Check adding a model from the
welcome screen, changing the default and reopening the picker. Verify that
the server receives only the reviewed patch after confirmation and that
generating a message alone leaves HEAD, the index and files intact.

For documentation-only changes, check relative links, headings, and whitespace.
Use `git diff --check` for tracked edits and check newly created files separately.
