# Working on github-desktop-tui

Build a keyboard-driven terminal app for the everyday workflows of GitHub Desktop.
Users should be able to see which repository and branch they are on, review exactly
what changed, and understand what an action will do before they take it.

These instructions apply throughout the repository. The chosen stack is **Rust,
Ratatui, and the Git CLI**.

## Before editing

1. Read [HANDOFF.md](HANDOFF.md) for the last session's progress. Check
   `git status --short --branch` and inspect the relevant files before relying on it.
2. Use [TODO.md](TODO.md) for the feature checklist, [CODEBASE.md](CODEBASE.md)
   for the project map and milestones,
   [TECHSTACK.md](TECHSTACK.md) for dependencies and commands, and
   [CODING_CONVENTION.md](CODING_CONVENTION.md) for implementation and test rules.
3. Distinguish proposals from existing behavior. Work on the requested scope and
   preserve unrelated local changes.

## Commit each completed function

Follow [HOW_TO_IMPLEMENT_FUNCTION.md](HOW_TO_IMPLEMENT_FUNCTION.md) for every
function or method you implement or fix. Once verified, **commit it locally
before starting the next function**. Include its tests and required wiring.
Preserve unrelated changes and report each commit hash.

Use Git for local work and **only `gh` for GitHub operations**. Keep all commits
local until the user explicitly asks to push. Follow the
[GitHub access rules](HOW_TO_IMPLEMENT_FUNCTION.md#local-commits-and-github-access).

## Protect the user's repositories

- Use disposable repositories for tests and manual demonstrations. Never exercise
  stage, commit, checkout, reset, clean, or push against a user's working copy as a test.
- Keep refresh and navigation read-only. Keep Git commands out of rendering code.
- Show the target repository, branch, and affected paths or refs before destructive
  operations. Require explicit confirmation and make cancellation safe.
- Keep credentials, private remote URLs, and raw repository contents out of logs,
  fixtures, and handoffs.

## Before finishing

- Run the [checks for the change](TECHSTACK.md#development-checks). Report what
  passed and what could not run. For UI changes, include the terminal scenarios tested.
- Update the relevant guide when the design, commands, or conventions change.
  Refresh [HANDOFF.md](HANDOFF.md) at a session boundary with the date, verified
  state, open decisions, and next concrete step.
- Keep project skills under `.agents/skills/` separate from
  application code. Use them when relevant to the task.
