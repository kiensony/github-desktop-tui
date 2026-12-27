# Keyboard and mouse guide

Press : then type a command and Enter. Uppercase words stand for values.
Brackets indicate optional arguments. Paths at the end may contain spaces.
Escape cancels. Ctrl-Y confirms the displayed write. Review every path.
Use j/k, PageUp/PageDown and Home/End to scroll a review.
Left and Right pan long lines. Home resets the view.

## Mouse and pane sizes

- Hover highlights a control without underlining it. Plain mode uses
  reverse video. The keyboard selection stays in place.
- Click a menu or a visible shortcut. Click outside a menu to close it.
  Click the repository name or path to open another worktree, the branch
  for branches or the count to refresh. Click a history row for details.
- Click a file for its patch. Click its checkbox to include the full file.
  The checkbox next to Files toggles all visible files. Click Staged or
  Unstaged above the patch to switch versions of a partially staged file.
- Scroll files and patches with the wheel. Shift-wheel or horizontal
  scrolling pans patches and reviews when the terminal reports it.
- Drag ◀▶ or either edge of the vertical divider. In Changes, [ and ]
  move it four columns. Below 78 columns or with accessible mode enabled,
  click a file to open its patch and ← Files to return. Tab switches panes.
- Click Split or press v. The two revisions appear when the patch has
  74 columns. Drag the second divider or use { and } to move it.
- In Changes, drag ▲▼ between the files and commit message. Press + to grow
  the commit panel or - to shrink it by one row. Extra rows show wrapped
  summary text and more of the description.
  Choose View → Reset pane sizes or press \ to restore all defaults.
  Pane sizes stay in memory across repository switches until you quit.
- Click Summary or Description to edit that field. Click text to move the caret.
  Review the displayed target before pressing and releasing on a yellow
  confirmation button. Drag off to cancel the click. Escape cancels the review.
- Launch with GDT_NO_MOUSE=1 to keep native terminal text selection.

## Top menu and welcome screen

Run github-desktop-tui without a path to reopen the last repository.
On first launch, or if that repository is unavailable, choose a repository
from the welcome screen. Run github-desktop-tui . to open the current worktree.

Press m or F10, then Left or Right for a menu and Up or Down for an action.
Enter selects. Escape cancels. Alt plus a menu initial also works in terminals
that support it. Disabled entries require an open repository.

- o or Ctrl-O opens recent paths and the folder browser. Type or paste a path,
  including ~/ paths. Tab switches sections. Right browses, Left goes up,
  Ctrl-U clears input and Enter opens the selected repository.
- A opens GitHub Accounts. See the GitHub CLI section below.
- p opens File → Preferences for AI models. Tab opens Color palette.
- l opens Clone repository from Welcome or Changes.

## Clone repository

Choose with 1, 2 or 3, click a row, or use the arrows and Enter.

1. GitHub account lists up to 200 repositories owned by the active GitHub.com
   account. Type to filter or enter OWNER/REPO directly.
2. URL accepts HTTPS, SSH (including git@HOST:OWNER/REPO.git) or file:/// paths.
   Leave out credentials, query strings and fragments.
3. GitHub Enterprise lists hosts with active saved accounts. Choose a host or
   enter a hostname without a scheme, port or path. Select a repository or
   type OWNER/REPO. Use A from Welcome or Changes to sign in or switch accounts.

Enter opens Clone destination. Type or paste to replace the suggestion.
Right or End lets you append. Ctrl-U clears the field. Use a new folder name,
a relative path, an absolute path or a ~/ path under an existing parent.

Click Browse or press Tab or Ctrl-O to choose a parent. Enter browses a
directory, including a worktree. Left goes up. Home highlights Use this folder.
Press Enter there to keep the final folder name under the chosen parent.
Escape returns without changing the destination.

Press Enter to review the source and full path. Scroll with arrows, the wheel,
Home or End. Ctrl-Y clones and opens the result. Escape cancels a transfer.
Inspect any partial directory before retrying.

## Changes

Tab switches focus. Use j/k to select a file or scroll its patch.
Use s for staged or worktree changes, r to refresh and / to filter.
Try :staged, :unstaged, :conflict, :M, :A, :D, :R or :? in the filter.
Space checks a file. Ctrl-A toggles all visible files. Checks survive filtering.
Escape clears a filter first, then clears checks. Press i to use staged changes.
[x] includes the full working file, replacing any partially staged version on
success. Unchecked files keep their staged edits. [S] marks staged versions in
index mode. An empty checked selection never falls back to the index.

For a partial commit, x toggles the first + or - line at or below the
top row and X toggles its hunk. Click a box beside + or - for a line or
beside @@ for the hunk. Use j/k or the arrows to scroll. A
replacement has a deletion and an addition. Check both to replace the
line. Press c to write the message, Ctrl-S to review and Ctrl-Y to commit.
The checks leave the index alone until confirmation.

Use the standard context and whitespace settings for line selection. If a
file has staged and working edits, use s to pick from the staged side.
Unchecked staged lines stay staged. To select working lines in that file,
review unstaging it first. Use i to clear checks before whole-file actions.
Use a, u or d for stage, unstage or discard. The index survives discard.

- stage [all|line|hunk]
- unstage [all|line|hunk]
- discard [all|line|hunk]

Without arguments these act on marks or the current file. All ignores filters.
For a line or hunk, scroll it to the first row of a normal text patch.
New text files support line staging. Use whole paths for mode changes,
renames, deletions and unstaging newly added files.

- ignore [PATTERN] appends to .gitignore. Defaults to this untracked path.
- c opens a commit draft. C amends staged changes. Enter moves from Summary
  to the optional Description. Enter there adds a line. Ctrl-S reviews.
- Tab and Shift-Tab switch fields. At the end of a draft, Tab can also
  complete a prefix. Shift-Tab always switches fields.
- Ctrl-A starts a co-author trailer. Ctrl-U clears the focused field.
  Backspace and Delete stay inside that field. Esc keeps the draft.
- undo returns an unpublished first or single-parent commit to the draft.
  The index stays staged. Clear an existing draft first.

## History and branches

- Click History beside Changes above the file list or press h to open the
  current branch's log. history [SKIP] shows up to 500 commits. Use
  history 500 from Changes for the next 500.
- Select a commit with ↑/↓ or j/k. ↑ beside its ID means no local remote-tracking
  ref contains it. Press Enter or click the commit to browse its changed files.
- Select a file for its patch. Enter or a click jumps to the first edit.
  Use Home for details, ↑/↓ or Page Up/Down to scroll, and ←/→ to pan.
- Tab cycles through commits, files and diff. Esc goes back one pane.
  Press h or click Changes to return directly. Browsing is read-only.
- show REF [PATH] shows details and patches. Merges use the first parent.
  range BASE TIP compares snapshots.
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

## Recent repositories and worktrees

- open PATH switches repositories. Relative paths start at the worktree root.
- repos [FILTER] lists recent paths. Enter opens the top row. Use open NUMBER or open ALIAS.
  Up to 32 paths persist unless GDT_NO_RECENTS is set. Drafts and aliases last for the session.
- alias [NAME] and group [LABEL] set or clear labels for the current entry.
- locate NUMBER PATH repairs a missing entry. forget NUMBER leaves files intact.
- worktree-add BRANCH PATH checks out an existing local branch.
- worktree-new BRANCH PATH creates a branch at HEAD and checks it out there.
- worktree-move FROM | TO renames a linked folder. Use absolute paths.
- worktree-remove PATH removes a clean worktree. worktree-prune clears stale entries.
- worktree-pr NUMBER PATH creates a worktree and checks out a PR there.

## Patch tools and local suggestions

- Press z in Changes, History or commit review to switch between Git diff and Color.
  Git diff uses colored text by default. Color keeps syntax colors consistent
  on green additions, red removals and charcoal context lines. Both keep the
  + and - signs. Plain appearance disables color backgrounds.
- f searches the patch. n and N cycle matches. Left and Right pan horizontally.
- v toggles paired lines on wide screens. t cycles tab width. w ignores space.
- e expands context. Turn off e and w before applying a hunk or line.
- image compares HEAD and index or index and worktree for the selected patch.
  Use a wide truecolor terminal. Plain mode shows the dimensions and size.
- lfs checks Git attributes and whether Git LFS is installed.
- During composition, the arrows, Home, End and Delete edit the draft.
  Tab completes a trailing #issue or @login prefix from recent commits or
  an emoji shortcode starting with a colon. Escape retains the draft.
- suggest creates an offline summary from checked or staged filenames.
- groups suggests folders. mark-group N selects one. Edit marks with Space.
- resolve ours or resolve theirs previews replacing a conflicted file.
  Compare the proposed contents carefully during rebase. Stage separately.

## AI commit messages

- g or Ctrl-G in a new commit draft opens the model picker. The command ai
  opens the same picker. Press p for Preferences or a to add a model.
  Highlight an installed Ollama model first to fill in its ID.
- Use ai copilot, ai ollama MODEL or ai saved NUMBER for direct review.
  Saved model numbers start at 1 and appear in Preferences.
- GitHub Copilot sends the diff online through gh copilot. The CLI may download
  Copilot and use your allowance. Sign in to GitHub.com in Accounts first.
- Ollama requires curl and a local model served on 127.0.0.1 port 11434.
- Only checked files and lines or the staged patch are included. The limit is
  16 KiB of UTF-8 text. Check context and deleted lines for secrets too.
- Enter reviews the request. Ctrl-Y sends the displayed patch. Escape cancels
  but cannot recall sent data. Ctrl-Z restores the previous draft after success.
- Edit the result. Ctrl-S reviews the commit. Ctrl-Y confirms it separately.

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

Press A to manage accounts from any repository or from the welcome screen.
- l starts GitHub.com sign-in. e accepts an Enterprise hostname.
  Use Ctrl-Y to confirm, then follow gh's browser prompts.
- Use arrows to select a saved account. Enter or s switches the global active
  account. d requests local sign-out. Confirm after checking host and login.
  This affects other gh users on this machine sharing the same configuration.
- r refreshes saved accounts. L lists repositories for the active account
  on the selected host. Environment credentials can override normal gh queries.
- p pins a selected saved identity to this repository. u clears the override.
  Account clones and Copilot use the active saved account on the relevant host.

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

- From the AI model list, click Color palette or press Tab. Use Up/Down,
  j/k or 1–5 to preview Slate, Forest, Dusk, Paper or Custom. Enter saves
  across repositories. Esc closes and Tab returns to AI models. Both
  discard unsaved palette changes.
- Press e to edit a copy of the selected palette in the Custom slot.
  Type or paste #RRGGBB. Tab or Shift-Tab applies a color and changes
  fields. Enter applies and returns to the list. Esc cancels the current
  field. Ctrl-U clears the input. Ctrl-S saves all palette changes.
  Plain mode hides the colors and keeps the hex values available.
- preferences or models opens the same AI model list as File → Preferences.
  Press a to add, e to edit or d then Ctrl-Y to remove a saved entry.
- Enter the model ID. Leave the URL blank for native Ollama. For a Chat
  Completions server, enter an HTTPS base URL or a local URL such as
  http://localhost:1234/v1. Use only the uppercase environment variable name
  for a bearer key, such as MODEL_API_KEY. Never paste an API key here.
- Tab changes fields, Ctrl-U clears a field, Ctrl-S saves and Escape cancels.
  The first model becomes the default across repositories. Select a model or
  Automatic and press Enter to change the default. Saving sends no patch.
- edit opens this working file. editor opens the root. shell and folder open tools.
- copy name, copy path or copy file requests terminal clipboard access (OSC 52).
- copy sha [REF], copy branch [NAME] or copy tag NAME copies a ref or commit ID.
- diagnostics shows versions and counts. settings lists Git preferences.
  Press p there for Preferences.
- set local KEY VALUE sets a repository override. set global KEY VALUE changes
  Git configuration for all repositories without a local override.

Keys include user.name, user.email, init.defaultBranch, desktop.editor and
desktop.shell. Specify executables without arguments. desktop.restrictedBranches
takes a comma-separated list for local warnings. No server rule query is implied.
Use desktop.appearance color or plain, desktop.accessible true or false for a
single pane, desktop.notify true or false for the bell and desktop.confirm normal
or twice. Destructive actions always require explicit confirmation.
