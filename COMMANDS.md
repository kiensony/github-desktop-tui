# Keyboard guide

Press : then type a command and Enter. Uppercase words stand for values.
Brackets indicate optional arguments. Paths at the end may contain spaces.
Escape cancels. Ctrl-Y confirms the displayed write. Review every path.
Use j/k, PageUp/PageDown and Home/End to scroll a review.

## Changes

Tab switches focus. Use j/k to select a file or scroll its patch.
Use s for staged or worktree changes, r to refresh and / to filter.
Try :staged, :unstaged, :conflict, :M, :A, :D, :R or :? in the filter.
Space marks paths across filters. Escape clears marks and filters.
Use a, u or d for stage, unstage or discard. The index survives discard.

- stage [all|line|hunk]
- unstage [all|line|hunk]
- discard [all|line|hunk]

Without arguments these act on marks or the current file. All ignores filters.
For a line or hunk, scroll it to the first row of a normal text patch.
New text files support line staging. Use whole paths for mode changes,
renames, deletions and unstaging newly added files.

- ignore [PATTERN] appends to .gitignore. Defaults to this untracked path.
- c opens a commit draft. C amends. Enter adds a line. Ctrl-S reviews.
- Ctrl-A starts a co-author trailer. Backspace edits. Ctrl-U clears.
- undo returns an unpublished first or single-parent commit to the draft.
  The index stays staged. Clear an existing draft first.

## History and branches

- history [SKIP] shows up to 500 commits. h opens it. Enter shows the top row.
- show REF [PATH] shows details and patches. range BASE TIP compares snapshots.
- branches [FILTER] lists refs by recency. * marks the current branch.
- compare REF shows commits unique to each side. tags [FILTER] lists tags.
- new NAME [BASE] creates a branch. switch NAME carries edits when safe.
- switch-stash NAME saves edits first. detach REF leaves the current branch.
- rename OLD NEW renames a local branch. delete NAME removes a merged branch.
- tag NAME REF MESSAGE creates an annotated tag. untag NAME deletes locally.
- stash [MESSAGE] saves changes including untracked files in a fresh entry.
- stashes lists entries. stash-show N previews one. Numbers start at zero.
- restore-stash N applies without deleting. drop N permanently removes it.
- worktrees lists linked paths, checked-out refs and missing entries.

## Integration

Start with a clean branch. Fetch before relying on local publication checks.
The conflict estimate checks overlapping paths. Git decides the actual result.

- merge REF integrates into the current branch. rebase REF replays onto it.
- squash-merge REF [MESSAGE] creates one combined commit.
- update [REF] merges the selected ref or the upstream or origin default.
- revert REF makes an inverse commit. pick SHA [SHA ...] applies in order.
- reset ANCESTOR moves the branch back and keeps changes unstaged.
- reorder SHA SHA ... lists the latest commits in desired oldest-first order.
- squash COUNT MESSAGE combines the last COUNT commits into one.
- Resolve conflicts, mark each resolved path with a, then use continue.
- abort cancels an interrupted operation and may lose resolution edits.

Rewrites require a linear suffix with a parent. If a sequence stops, refresh
and inspect its state. Earlier steps can remain applied. Never retry blindly.

## Session repositories and worktrees

- open PATH switches repositories. Relative paths start at the worktree root.
- repos [FILTER] shows this session's recent paths. Use open NUMBER or open ALIAS.
- alias [NAME] and group [LABEL] set or clear labels for the current entry.
- locate NUMBER PATH repairs a missing entry. forget NUMBER leaves files intact.
- worktree-add BRANCH PATH checks out an existing local branch.
- worktree-new BRANCH PATH creates a branch at HEAD and checks it out there.
- worktree-move FROM | TO renames a linked folder. Use absolute paths.
- worktree-remove PATH removes a clean worktree. worktree-prune clears stale entries.
- worktree-pr NUMBER PATH creates a worktree and checks out a PR there.

## Patch tools and local suggestions

- f searches the patch. n and N cycle matches. Left and Right pan horizontally.
- v toggles paired lines on wide screens. t cycles tab width. w ignores space.
- e expands context. Turn off e and w before applying a hunk or line.
- image compares HEAD and index or index and worktree for the selected patch.
  Use a wide truecolor terminal. Plain mode shows the dimensions and size.
- lfs checks Git attributes and whether Git LFS is installed.
- During composition, the arrows, Home, End and Delete edit the draft.
  Tab completes a trailing #issue or @login prefix from recent commits or
  an emoji shortcode starting with a colon. Escape retains the draft.
- suggest starts an editable summary from staged filenames.
- groups suggests folders. mark-group N selects one. Edit marks with Space.
- resolve ours or resolve theirs previews replacing a conflicted file.
  Compare the proposed contents carefully during rebase. Stage separately.

## Remotes

Use credential helpers. Never include credentials or URL tokens in commands.

- remotes shows destinations, upstream counts and the age of FETCH_HEAD.
- remote NAME URL adds a remote or changes its fetch URL.
- target NAME sets the default push remote. track REMOTE/BRANCH sets upstream.
- fetch NAME updates tracking refs. pull permits only fast-forward integration.
- auto-fetch NAME opts the current repository into five-minute session fetches.
  auto-fetch off stops future runs. A failed fetch disables that watch.
- publish-branch NAME pushes the current branch and sets upstream.
- push NAME sends just this branch. push-tag NAME TAG sends one local tag.
- delete-remote NAME BRANCH removes a remote branch using a lease.
- lease NAME EXPECTED_SHA rewrites the remote branch with a pinned lease.
  Fetch and compare first. Use the full reviewed remote tip. Ctrl-Y still applies.

## GitHub CLI

- login HOST opens gh login. whoami shows the active login. my-repos lists repos.
- switch-account HOST/USER changes the global gh account on that host.
- account HOST/USER selects a saved gh identity for this repository.
  account default clears the override. Git author and transport are separate.
- publish OWNER/NAME private|public DESCRIPTION creates a GitHub repository
  with a remote named github. Publish the branch separately.
- github [REF] opens the repository or commit. github-file opens the selected file.
- prs [FILTER] searches up to 200 open pull requests by number, title or branch.
- pr [NUMBER] shows metadata, files and patch. Omit NUMBER for the current branch.
- pr-checkout NUMBER checks out a pull request as pr-NUMBER.
- pr-new BASE previews a local three-dot diff then opens a browser form.
  Verify that the selected base and head are published and up to date.
- issue-new opens the new issue form. pr-open NUMBER opens a discussion.
- checks [NUMBER] shows PR checks. runs lists workflow runs. run ID shows steps.
- rerun ID requests failed jobs again and refreshes their status once.

## Tools and preferences

- edit opens this working file. editor opens the root. shell and folder open tools.
- copy name, copy path or copy file requests terminal clipboard access (OSC 52).
- copy sha [REF], copy branch [NAME] or copy tag NAME copies a ref or commit ID.
- diagnostics shows versions and counts. settings lists supported preferences.
- set local KEY VALUE sets a repository override. set global KEY VALUE changes
  Git configuration for all repositories without a local override.

Keys include user.name, user.email, init.defaultBranch, desktop.editor and
desktop.shell. Specify executables without arguments. desktop.restrictedBranches
takes a comma-separated list for local warnings. No server rule query is implied.
Use desktop.appearance color or plain, desktop.accessible true or false for a
single pane, desktop.notify true or false for the bell and desktop.confirm normal
or twice. Destructive actions always require explicit confirmation.
