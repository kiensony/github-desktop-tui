# 2026-12-17 20:21 UTC+07:00 · Project handoff

This is a snapshot. Recheck the branch, working tree, files, and any relevant
issues or pull requests before relying on it.

## Where things stand

- The owner chose **Rust, Ratatui, and the Git CLI** for a terminal version of
  GitHub Desktop. The supporting tools and milestone order remain proposals.
- [TODO.md](TODO.md) maps GitHub Desktop features to proposed TUI milestones.
  Implementation has not started. There is no `Cargo.toml`, application source,
  or Rust test suite. The skills under `.agents/` remain local and untracked.
- Use Git for local commits and only `gh` for GitHub access. Keep commits local
  until the user explicitly requests a push.
- Rust, Cargo, rustfmt, Clippy, and Git were available locally. The
  [Git read commands](TECHSTACK.md#git-read-operations) were exercised in
  temporary repositories, including a file with both staged and unstaged edits.
  No application build or tests could run yet.

## Suggested next task

Start the [read-only Changes view](CODEBASE.md#proposed-first-milestone).
Follow the [per-function workflow](HOW_TO_IMPLEMENT_FUNCTION.md) and commit
each verified function before moving to the next one.

1. Check `git status --short --branch`. If the package is still absent, initialize
   a Rust binary in this existing repository with `cargo init --bin --vcs none .`,
   ignore `/target/`, and select compatible Ratatui and Crossterm versions.
2. Test the status parser with an unborn branch and a file with both staged and
   unstaged changes. Implement and commit the parser, then tackle the Git reader.
3. Render the repository, branch, and file list with a working quit action.
   Check clean, modified, and invalid repository paths and verify terminal cleanup.
   Run the [Cargo checks](TECHSTACK.md#development-checks).

The first checkpoint is a usable status screen. Diff navigation can follow.
Keep the actual project map and this handoff current as code lands.

## Suggested skills

Use `grill-me` for unresolved interaction choices, `test-driven-development`
for the parser, and `verification-before-completion` for the final checks.
Use `handoff` when preparing the next session.
