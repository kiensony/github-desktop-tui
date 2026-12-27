# GitHub Desktop TUI feature checklist

This backlog maps user-facing workflows from [GitHub Desktop at `aff8f71`][desktop]
to the Rust TUI. The order follows the [project map](CODEBASE.md#changes-and-navigation).
**TUI** marks terminal-specific additions or changes to Desktop's interaction model.
AI drafts are opt-in and can use GitHub Copilot, an installed Ollama model
or a user-configured Chat Completions endpoint.

Check a box after verifying the behavior. A feature can take several [function commits](HOW_TO_IMPLEMENT_FUNCTION.md).
The remote actions below describe product features. They give agents no permission
to push this project.

## Verification scope

Checked entries cover the implemented terminal workflow. Local Git tests use
disposable repositories, including a bare remote. GitHub-specific screens and
actions were exercised offline with synthetic CLI responses and command plans.
Local Ollama generation was exercised with a synthetic diff through both
the native API and Chat Completions. External model providers, GitHub account
sign-in, Copilot, hosted checks, forks, browser forms and publishing still
need a separate end-to-end check with an authorized account.
See [COMMANDS.md](COMMANDS.md) for usage and [HANDOFF.md](HANDOFF.md) for
limitations.

## 1. Read-only Changes view

### First checkpoint — repository status

- [x] **TUI** Open an explicit path or `.`, including a subdirectory of a worktree.
- [x] Explain how to recover when Git is missing or the path is outside a repository.
- [x] **TUI** Reopen the last repository by default. Offer a welcome screen with Ctrl-O on first launch or if reopening fails.
- [x] **TUI** Navigate the desktop menu bar with F10, arrows, Enter and Escape.
- [x] **TUI** Click menus, repository controls, file checkboxes, dialogs and draft actions. Scroll with the wheel and confirm writes with a deliberate click.
- [x] **TUI** Resize the file list, commit panel and patch by dragging dividers or using the keyboard. Keep the sizes across repository switches.
- [x] Show the repository name, worktree path, current branch, and changed-file count.
- [x] Distinguish a clean tree, a branch with no commits, and a detached HEAD.
- [x] List added, modified, renamed, deleted, untracked, and conflicted paths.
- [x] **TUI** Show index and worktree status independently, including both changes on the same path.
- [x] **TUI** Navigate with the keyboard, show key hints, resize the view, and restore the terminal on exit.
- [x] Refresh after external edits while retaining the selected file if it still exists.

### Second checkpoint — review a patch

- [x] Select a file to see a scrollable diff with line numbers and hunk headers. Switch between Git diff and Color backgrounds.
- [x] **TUI** Switch between the staged and unstaged patches for a partially staged file.
- [x] Preview new files and explain why a binary, conflicted, or oversized file has no ordinary patch.
- [x] Show both the old and new paths of a rename.
- [x] Filter the file list by path or change type and clear all filters.
- [x] **TUI** Keep navigation responsive and ignore stale diff results after the selection changes.

**Milestone check.** Open a disposable repository offline with a partially staged
file. Inspect both patches, refresh, resize, and quit. Verify that the index,
working files, and branch tip are unchanged.

References include the [Changes sidebar][changes], [diff viewers][diff], and
[Desktop keyboard shortcuts][keys].

## 2. Select changes and commit

### What goes into the commit

- [x] Include or exclude one file, multiple selected files, or the entire change list.
- [x] Commit checked working files directly while preserving other staged paths.
- [x] Check individual hunks and lines in a text diff and commit them alongside whole files.
- [x] **TUI** Stage and unstage selections without losing existing partial changes.
- [x] Filter by inclusion status and warn when a filter hides changes about to be committed.
- [x] Preview the exact patch that will be committed and show its destination branch.
- [x] Add a file or pattern to `.gitignore` and refresh the list.
- [x] Discard selected lines, selected files, or all changes after preview and confirmation.

### Commit editor

- [x] Edit the summary and optional multiline description in separate fields, preserving the draft on failure.
- [x] Display the active author and let the user add or remove co-authors.
- [x] Suggest issue references, usernames, and emoji while composing a message.
- [x] Warn about oversized files and branch restrictions before committing.
- [x] Create the first commit in an empty repository or a normal commit on the active branch.
- [x] Show hook progress and actionable errors, then refresh Changes and History on success.
- [x] Undo the latest unpushed commit and return its changes to the editor.
- [x] Amend the latest commit's message or contents, warning if it was published.

See [Desktop's commit workflow][commit-guide] and [commit editor][editor].

## 3. History and branches

### Inspect and edit history

- [x] Switch between Changes and History without losing the current selection.
- [x] Browse older commits with author, date, subject, tags, and unpushed status.
- [x] Inspect a commit's description, changed files, and per-file patches.
- [x] Select a range of commits to review their combined changes.
- [x] Copy a commit SHA or open the corresponding commit on GitHub.
- [x] Check out a historical commit and explain how to return from detached HEAD.
- [x] Create a branch from a selected commit.
- [x] Revert a commit by creating a new inverse commit.
- [x] Reset to an eligible earlier commit and retain the removed commits' changes locally.
- [x] Cherry-pick one or more commits onto a chosen branch.
- [x] Reorder commits with a preview of the resulting sequence.
- [x] Squash selected commits and edit the combined message.
- [x] Create an annotated tag at a commit, copy its name, or delete it after confirmation.

### Branches and stashes

- [x] Search local, remote, recent, and default branches and identify the active branch.
- [x] Create a branch from a chosen base and validate the new name.
- [x] Switch branches, offering to carry local edits or stash them on the starting branch.
- [x] Rename a local branch or copy its name.
- [x] Delete a branch with separate choices for local and remote deletion.
- [x] Stash changes and warn before replacing an existing stash.
- [x] Inspect a stash's files and patches, restore it, or confirm its removal.
- [x] Compare branches in both directions and inspect the commits unique to each.
- [x] Update the active branch from its default or fork contribution branch.

### Merge, rebase, and conflict recovery

- [x] Preview whether integrating the selected branch is likely to conflict.
- [x] Merge another branch into the active branch.
- [x] Squash and merge another branch as one commit.
- [x] Rebase the active branch onto a selected base.
- [x] List unresolved files, open an editor, and recognize completed resolutions.
- [x] Offer the appropriate continue or abort action after an interrupted operation.
- [x] Warn before rewriting published history and explain the effect on collaborators.

See [history actions][history], [multi-commit operations][operations], and
[tag management][tags].

## 4. Remotes and GitHub

### Repository setup and synchronization

- [x] Create a repository with optional README, ignore template, and license.
- [x] Add an existing local repository, including one without a GitHub remote.
- [x] Choose a GitHub account, URL or GitHub Enterprise as the clone source.
- [x] **TUI** Browse or type the destination for any source, review it and clone from Welcome or Changes.
- [x] Show clone progress, cancellation, and recovery from a failed clone.
- [x] Publish a local repository with an explicit owner, name, description, and visibility.
- [x] Inspect and change the remote URL.
- [x] Configure a fork's upstream and choose where contributions should go.
- [x] Fetch on demand and show the last fetch time and ahead/behind counts.
- [x] Allow optional background fetching for known repositories.
- [x] Pull incoming changes and guide the user through divergence or conflicts.
- [x] Publish a new branch and show its upstream.
- [x] Push local commits or selected tags only on explicit user action.
- [x] Explain rejected pushes, branch rules, and secret protection without exposing secrets.
- [x] For rewritten history, show the affected remote branch and require separate confirmation.

### Pull requests and checks

- [x] List and filter open pull requests by number, title, or branch.
- [x] Show the pull request associated with the current branch.
- [x] Check out a pull request locally, including one from a fork.
- [x] Preview the base, head, changed files, diffs, and mergeability before opening a pull request.
- [x] Open the GitHub form to finish creating a pull request or issue.
- [x] Open an existing pull request on GitHub for discussion, review, or merging.
- [x] Display pending, passing, and failed checks with job and step details.
- [x] Re-run a failed check when authorized and refresh its status.

See [repository and branch commands][menu], [pull request workflows][prs],
and [check runs][checks].

## Additional Desktop workflows

### Repository list and worktrees

- [x] Group and filter known repositories, switch between them, and reopen recent ones.
- [x] Set or clear a local alias and copy the repository name or path.
- [x] Locate a moved repository or remove a missing entry without deleting its files.
- [x] Open a repository or file in an editor, file manager, shell, or on GitHub as applicable.
- [x] List linked worktrees with paths and checked-out branches or commits.
- [x] Create a worktree for a new branch, existing branch, or pull request.
- [x] Switch worktrees and show when a branch is already checked out elsewhere.
- [x] Rename a worktree, copy its path, or remove it after checking for local changes.
- [x] Identify missing worktree folders and offer to clean up stale entries.

### Diff tools and large files

- [x] Toggle unified and side-by-side views when terminal width permits.
- [x] **TUI** Resize the old and new revision panes independently of the file list and reset both widths.
- [x] Hide whitespace-only changes and adjust tab width.
- [x] Expand surrounding context or show the entire file.
- [x] Search within a patch and jump between matches.
- [x] Keep syntax colors consistent across diff backgrounds and keep addition and deletion markers readable without color.
- [x] **TUI** Compare image revisions in a capable viewer and offer a text fallback.
- [x] Show submodule pointer changes and the old and new commit IDs.
- [x] Detect Git LFS repositories and explain how to handle missing LFS support.

### Accounts, settings, and help

- [x] **TUI** Use `gh` for GitHub account access and keep local workflows available when signed out.
- [x] Support GitHub.com and Enterprise hosts, account switching, and reauthentication.
- [x] **TUI** Manage stored accounts, browser sign-in and local sign-out from the top menu.
- [x] Choose an account per repository independently of the Git author identity.
- [x] Configure author name, email, default branch name, and repository-specific overrides.
- [x] Set the preferred editor, shell, appearance, accessibility, and notification options.
- [x] **TUI** Preview and save a [color palette](README.md#choose-a-color-palette), edit custom colors and highlight hovered controls without underlining.
- [x] Configure confirmation prompts while keeping destructive actions explicit.
- [x] Show contextual shortcuts, onboarding help, version information, and sanitized diagnostics.

### Optional assisted workflows

- [x] Offer an opt-in commit message draft for the reviewed changes.
- [x] **TUI** Add, edit and remove models in Preferences and keep a default across repositories.
- [x] **TUI** Use a compatible Chat Completions server with an optional API key supplied through the environment.
- [x] **TUI** Review the AI provider and exact patch, cancel generation and restore a previous draft.
- [x] Preview suggested commit groups and let the user edit each group before committing.
- [x] Review suggested conflict resolutions per file before applying them.

These items draw on [repository controls][repos], [worktrees][worktrees],
[preferences][prefs], and [upstream release notes][releases]. Filename suggestions,
groups and conflict previews use local data. AI drafts require explicit
confirmation before the selected provider receives the reviewed patch.

[desktop]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a
[menu]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/main-process/menu/build-default-menu.ts
[changes]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/changes/sidebar.tsx
[diff]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/diff
[keys]: https://docs.github.com/en/desktop/overview/github-desktop-keyboard-shortcuts
[commit-guide]: https://docs.github.com/en/desktop/making-changes-in-a-branch/committing-and-reviewing-changes-to-your-project-in-github-desktop
[editor]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/changes/commit-message.tsx
[history]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/history/commit-list.tsx
[operations]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/multi-commit-operation
[tags]: https://docs.github.com/en/desktop/managing-commits/managing-tags-in-github-desktop
[prs]: https://docs.github.com/en/desktop/working-with-your-remote-repository-on-github-or-github-enterprise/viewing-a-pull-request-in-github-desktop
[checks]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/check-runs
[repos]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/repositories-list/repository-list-item-context-menu.ts
[worktrees]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/worktrees
[prefs]: https://github.com/desktop/desktop/tree/aff8f712482c03b12cd27d1ae5054b3169f61d5a/app/src/ui/preferences
[releases]: https://github.com/desktop/desktop/blob/aff8f712482c03b12cd27d1ae5054b3169f61d5a/changelog.json
