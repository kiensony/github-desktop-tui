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
