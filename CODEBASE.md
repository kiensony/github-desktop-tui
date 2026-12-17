# Project map

GitHub Desktop TUI aims to bring the **Changes** and **History** workflows to
the terminal. The first useful screen should answer three questions at a glance.
Which branch am I on? Which files changed? What would go into my next commit?

## Current repository

The repository is at the documentation stage. There is no Cargo manifest,
application source, or test suite yet. See [HANDOFF.md](HANDOFF.md) for the
latest checkpoint.

| Location | Purpose |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Instructions for contributors using coding agents |
| [TODO.md](TODO.md) | GitHub Desktop feature checklist and proposed TUI milestones |
| [HOW_TO_IMPLEMENT_FUNCTION.md](HOW_TO_IMPLEMENT_FUNCTION.md) | Implement, verify, and commit one function at a time |
| [TECHSTACK.md](TECHSTACK.md) | Technology choices, Git commands, and development checks |
| [CODING_CONVENTION.md](CODING_CONVENTION.md) | Rust, terminal, Git, and testing conventions |
| [HANDOFF.md](HANDOFF.md) | Current state and next task |
| `.agents/skills/` | Local agent skills, kept outside the documentation commit |

## Proposed Rust layout

Start with one Cargo package. Add modules as their first callers and tests appear.

```text
Cargo.toml           Package and dependencies
Cargo.lock           Reproducible dependency resolution for the binary
src/
  main.rs            Parse the repository path, start the app, report exit errors
  lib.rs             Expose the app and Git boundary to integration tests
  terminal.rs        Enter and restore terminal mode, read input, drive redraws
  app.rs             Hold selection, focus, pending requests, and errors
  git/
    mod.rs           Run Git for a specific worktree and return typed results
    status.rs        Parse branch headers, path records, and index/worktree states
    diff.rs          Load a staged or unstaged patch for a selected path
  ui.rs              Render the header, changes list, diff, and key hints
tests/
  repository.rs      Exercise the Git boundary in disposable worktrees
```

## Proposed first milestone

Open the current directory or a supplied path in a **read-only Changes view**.
Allow local use without GitHub credentials or a network connection.

1. Resolve the worktree and show the repository, branch, and changed paths.
   Distinguish a clean tree, a branch with no commits, detached HEAD, and a
   directory outside a repository.
2. Let the user select a file and inspect its staged or unstaged diff. If a file
   has both kinds of changes, expose both views. Label untracked files, conflicts,
   and binary changes explicitly when a regular text diff is unavailable.
3. Support keyboard navigation, refresh, help, resize, and quit. Keep the current
   selection on refresh when the same path and change kind still exist.

### How a selection reaches the screen

The terminal loop translates a key into an action. The app updates the selection
and requests a diff. A worker runs Git and returns a result tagged with the
repository, path, change kind, and request ID. The app accepts only the current
request. Ratatui draws the resulting state.

For example, if the user moves from file A to file B while A is loading, a late
result for A must never replace B's patch. Cover this case with a state test.

## Later milestones

- **Commit workflow** — stage and unstage selected changes, review the index,
  write a summary and optional description, and commit.
- **History and branches** — browse commits and patches, create and switch
  branches, and explain when local changes block a switch.
- **Remotes** — fetch, pull, and push with visible upstream and progress information.
  Decide separately which GitHub-specific features need authentication.

These milestones are proposals. Move implemented behavior into the current map
as it lands.
