# GitHub Desktop TUI

A keyboard-driven Git client for Unix terminals. Start in **Changes** to see
which branch is active, which files have edits, and what is staged. Press
`h` for History or `:help` and Enter for the [command guide](COMMANDS.md).

## Run

Install stable Rust and Git. GitHub integration uses the optional GitHub CLI
(`gh`). You can inspect and edit local repositories offline.

```sh
cargo run --locked -- /path/to/worktree
cargo install --locked --path .
github-desktop-tui
```

The path can be a subdirectory. Omitting it opens the current directory.
Setup commands create a new directory. Review any generated files, including
the year and copyright holder placeholders in the MIT template.

```sh
github-desktop-tui --init my-project --readme --rust-ignore --mit
github-desktop-tui --clone OWNER/REPO new-directory
```

Clone accepts a GitHub URL, an absolute local path or a local file URL.
Press q during transfer to cancel. A failed clone may leave a partial folder.
Check it before retrying with a fresh destination.

## Review a change

1. Use the arrows or `j` and `k` to select a file. The **I** column shows the
   index and **W** shows the worktree. A dot means unchanged. `M M` means
   the file has both staged and unstaged modifications.
2. Press `s` to compare the two patches. Use Tab to focus the patch and
   `f` to find text. Press `r` after an external edit.
3. Mark files with Space, then press `a` to review staging. For a single hunk,
   scroll its header to the first patch row and enter `:stage hunk`.
4. Check the target and the preview. Escape cancels. Ctrl-Y confirms.
5. Press `c`, type a summary and optional description, then press Ctrl-S.
   Review the entire index, including anything hidden by a filter.
   Ctrl-Y creates the commit. Press `h` to inspect it and `q` in Changes to exit.

## Scope and safety

- Open trusted repositories. Installed Git hooks, filters and configured tools
  can run with your permissions. Never paste credentials into commands.
- Review writes before confirming. A changed preview requires a fresh review.
  Git operations with several steps can stop partway through. Inspect the
  worktree before continuing. Escape cancels a pending review.
- Discard permanently removes selected unstaged edits and untracked files.
  Staged content stays in the index. A branch rewrite can affect collaborators.
- Drafts, recent paths, aliases, groups and background fetch choices last for
  the session. Git configuration and completed operations persist.
- GitHub actions have offline integration coverage. Live hosted workflows
  and browser handoffs still require verification with an authorized account.
- Current limits include Unix paths, a 1 MiB file patch limit, bounded review
  output and synchronous command reviews and writes. See the
  [project map](CODEBASE.md), [checks](TECHSTACK.md#development-checks)
  and [feature checklist](TODO.md).
