# Project map

The Rust binary opens a worktree in Changes. See [README.md](README.md) for
setup, [COMMANDS.md](COMMANDS.md) for controls and [TODO.md](TODO.md) for
feature coverage. [HANDOFF.md](HANDOFF.md) records verification limits.

## Runtime

| Location | Purpose |
| --- | --- |
| [src/main.rs](src/main.rs) | CLI, terminal lifecycle, patch and fetch workers, dispatch |
| [src/setup.rs](src/setup.rs) | Create repositories and clone into unused paths |
| [src/lib.rs](src/lib.rs) | Modules shared by binary and tests |
| [src/app.rs](src/app.rs) | Selection, filters, requests and shared state |
| [Session state](src/app/session.rs) | Repository switching and preferences |
| [Fetch worker](src/app/fetch.rs) | Background fetch opt-in and scheduling |
| [Image comparison](src/app/image.rs) | Bounded before and after thumbnails |
| [Local suggestions](src/app/suggestions.rs) | Drafts, groups and completion |
| [src/input.rs](src/input.rs) | Keyboard bindings and modal focus |
| [src/ui.rs](src/ui.rs) | Stateless Ratatui rendering, escaping, numbered and paired patches |
| [src/git/mod.rs](src/git/mod.rs) | Git process boundary and worktree discovery |
| [src/git/status.rs](src/git/status.rs) | NUL-delimited porcelain v2 parser |
| [src/git/diff.rs](src/git/diff.rs) | File patches and line or hunk selection |
| [src/github.rs](src/github.rs) | Optional GitHub CLI process boundary |

## Review and execution

[The workflow module](src/workflow.rs) builds read-only views and explicit
write plans. The latter include a status snapshot, steps and additional data
for checking that the preview still applies. The terminal routes confirmation
to the executor, which regenerates the plan before running the first step.
A failure can leave earlier steps applied. The application refreshes after
attempted writes and preserves failed drafts.

| Module | Commands |
| --- | --- |
| [workflow.rs](src/workflow.rs) | Command routing, review snapshots and execution |
| [index.rs](src/workflow/index.rs) | File and patch selection, commit, amend and undo |
| [history.rs](src/workflow/history.rs) | Read-only views, reorder and squash |
| [refs.rs](src/workflow/refs.rs) | Branches, tags and stashes |
| [integration.rs](src/workflow/integration.rs) | History operations and conflict recovery |
| [worktree.rs](src/workflow/worktree.rs) | Linked worktree lifecycle |
| [remote.rs](src/workflow/remote.rs) | Transport, leases, tracking and background fetch opt-in |
| [github.rs](src/workflow/github.rs) | GitHub account, publication, PR and checks |
| [external.rs](src/workflow/external.rs) | Editor, shell, login, file manager, clipboard |
| [settings.rs](src/workflow/settings.rs) | Git configuration, diagnostics and LFS |

## Changes and navigation

Status is read at startup and refresh. Selection is matched by raw path.
A patch request includes the repository, file, side, options and generation.
A worker skips queued obsolete requests. The app ignores responses that no
longer match. Rendering never runs Git. History opens as a scrollable view,
leaving Changes intact. Per-repository session settings are independent of
the Git index.

## Tests and contributor guides

- Unit tests beside production code cover parsers, state, input and TestBackend.
- [Repository tests](tests/repository.rs) exercise disposable worktrees and
  local transport. [CLI tests](tests/cli.rs) verify startup errors.
- [Terminal scenarios](tests/terminal.py) use a pseudo-terminal, actual Git
  and a test-only gh substitute for hosted actions.
- [Technology and checks](TECHSTACK.md), [conventions](CODING_CONVENTION.md)
  and [function commits](HOW_TO_IMPLEMENT_FUNCTION.md) describe development.
  See [AGENTS.md](AGENTS.md) for repository instructions.
