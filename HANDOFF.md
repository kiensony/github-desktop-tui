# 2026-12-17 · GitHub Desktop TUI handoff

## Current state

The Rust 2024 binary runs on Unix terminals. Use `cargo run --locked -- PATH`
or omit PATH for the current directory. Start with the [README](README.md),
[command guide](COMMANDS.md) and [project map](CODEBASE.md). The guide is
also available inside the app with `:help` and Enter.

All 107 [checklist entries](TODO.md) have an implementation with local or
offline workflow coverage. This is a development build. Hosted behavior has
not been verified against real accounts. Code and tests are committed locally
on main. The original remote-tracking branch was already marked gone.
The local untracked .agents/ directory remains separate. Nothing was pushed.

## Verified on Linux

- Rust 1.97.1, Git 2.53.0 and gh 2.46.0 were installed.
- Formatting, Clippy with warnings denied, all 57 Rust tests, debug build,
  locked offline release build, documentation links and whitespace passed.
- `python3 tests/terminal.py` passed. It exercises startup, refresh, resize,
  raw mode and screen restoration, bracketed paste, cancelled discard,
  staging, commit, amendment draft, failed hook recovery, History, clipboard
  requests, editor handoff and offline GitHub workflows.
- A separate tmux run at 105×20 and 38×9 verified the documented Cargo launch,
  both sides of a partially staged file, refresh, resize and exit. HEAD, the
  index bytes and working file stayed unchanged while browsing.
- Git integration tests use disposable directories, including a bare remote
  for pushes, tag selection, leases and rejection cases. The terminal tests
  substitute a test-only gh executable for hosted workflows. They do not
  publish, authenticate, open browser windows or contact GitHub.

## Limits and next steps

- The app uses Unix filesystem and process APIs. Decide whether to support
  Windows before packaging. Repository lists, labels, background fetch
  choices and drafts live for the session. No external AI provider is used.
- File previews are capped at 1 MiB. Reviews are bounded. Partial operations
  exclude some file types and mode changes. Conflict estimates use overlapping
  paths. Publication warnings depend on local tracking refs and settings.
- Patch loading and opt-in fetch run on workers. Other commands can block the
  input loop. Confirmed sequences can stop with some steps already applied.
- Next, exercise read-only PR and check views against an authorized test account.
  Separately authorize any external writes. Verify hosted publication, fork
  checkout, browser forms, Enterprise authentication and reruns in a disposable
  project before advertising live GitHub support. Only use gh for GitHub.
- For further work, recheck the branch and follow the [per-function workflow](HOW_TO_IMPLEMENT_FUNCTION.md).
  Run the [development checks](TECHSTACK.md#development-checks).

## Implementation commits

The following local commits start after the original baseline `44be445`.
The handoff commit itself is reported separately.

```text
4f247b6 Parse porcelain v2 branch and independent file changes
1a53853 Run literal Git commands with bounded output and sanitized errors
03fe0ad Discover nested worktrees and read status without updating the index
663c103 Load bounded staged, worktree and new file patches
4e37cf6 Escape terminal and bidirectional controls in displayed text
d3d715f Track old and new line numbers across unified diff hunks
021c422 Retain selection, filter changes and reject stale patch responses
bc4f8be Route navigation and filter editing through contextual keys
d6566bd Render responsive Changes and numbered patch panes with keyboard help
ec5c4d0 Launch the Changes TUI with asynchronous previews and terminal cleanup
f924892 Extract an individual hunk or line for forward and reverse application
ddcd38f Preview selected file, hunk and line operations before modifying Git
8f515cf Review exact index changes, author, hidden paths and history rewrite risks
3a5933e Route reviewed commands and safely preview literal ignore rules
88315fb Keep commit author previews stable across clock changes
d96e914 Revalidate and execute confirmed steps while preserving partial changes
e7205b8 Prioritize review cancellation and multiline commit editing over shortcuts
f32cba1 Show review targets, pending marks and multiline drafts in the terminal
3e69d79 Connect confirmed edits and commits to keyboard workflows and refresh
0be884e Browse commit history, ranges, refs, comparisons, stashes and worktrees
7694463 Navigate History and return to previous commit and Changes selections
1be76b8 Review branch changes, annotated tags, detached checkout and stash management
c0864e2 Preview integration risks and support merge, rebase, pick, revert and recovery
5c8e5ca Preview and rewrite verified linear commit sequences
64d2594 Expose the command guide and verify multi-commit and integration workflows
3d2654a Manage linked worktrees and protect local and ignored files on removal
d6d8a5b Switch repositories and worktrees while retaining session aliases and drafts
14754f1 Review remote destinations, tracking, fast-forward pulls and explicit ref updates
bd8bf8f Run bounded noninteractive gh requests with repository-specific accounts
721085c Add gh-backed repository, PR and check views with reviewed actions
42ac0e5 Initialize a new repository with optional README, Rust ignore and MIT template
5ba6ae9 Clone into a fresh path with sanitized progress and cancellable transfer
1be8181 Search patches in both directions with wrapped keyboard navigation
c4409a3 Pair split patch lines and emphasize keywords and search matches
1781d4b Complete issue references and usernames from local history and offer emoji
31e675d Suggest editable commit groups and drafts locally without sending code
a92413e Compare both conflict candidates before replacing a working file
8e0f86d Review scoped Git settings and report LFS and sanitized diagnostics
c2d04d1 Apply plain and single-pane display, bell and stronger confirmation preferences
c25b80d Review editor, shell, file manager, clipboard and gh login handoffs
e0330c5 Avoid cursor queries on return from external tools and verify hook failures
27ff535 Require opt-in and revalidate per-session background fetch targets
df3675f Fetch watched remotes off the input thread and stop on failure
a0e7ca2 Restrict remote updates to a single reviewed ref and reject mirror remotes
99bd290 Commit reviewed squash merges and resolve fork and default update branches
e827b8a Warn about restricted branches and identify oversized staged paths only
a931e3d Compare bounded image revisions as truecolor thumbnails with text fallback
51c4aea Verify old and new submodule commit IDs in ordinary patch view
38295df Review pull request worktree targets and refresh checks after reruns
9bebe23 Distinguish rejected updates and secrets while verifying local bare transport
52e7449 Handle file URLs locally and verify cancellation, progress and clone recovery
8a1c29e Return success after noninteractive setup and protect raw mode during cloning
e7ee84c Preview global gh account switching and browsing a literal file path
195cccd Keep global account switching independent of local gh overrides
8a78196 Show the reviewed worktree and branch even after an external switch
dc93f5b Exercise PR checkout, worktree isolation and interactive login offline
a004efc Undo an unpublished initial commit without losing partial edits or drafts
60abc28 Stage individual new-file lines and verify literal discards and mixed hunks
548fa10 Edit Unicode drafts in place and preload existing messages when amending
37166ed Document setup, keyboard controls, workflow boundaries and verification
ad4f0f6 Group application state and reviewed operations into focused Rust modules
6d54cc4 Treat bracketed pastes as text and disable paste mode before terminal handoffs
1f3f406 Keep branch, counts and active input visible in narrow terminals
```
