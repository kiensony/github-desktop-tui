# 2026-12-28 · GitHub Desktop TUI handoff

## Current state

The Rust 2024 binary runs on Unix terminals. Launch with `cargo run --locked`
or `cargo run --locked -- PATH`. See the [README](README.md),
[command guide](COMMANDS.md) and [project map](CODEBASE.md). The guide also
opens with `:help` and Enter. All 119 [checklist entries](TODO.md) have
implementations. Hosted verification is still pending.

- **p** then **Tab** opens [Color palette](README.md#choose-a-color-palette).
  Preview Slate (the default), Forest, Dusk, Paper or Custom with 1–5,
  arrows or the mouse. Press e to edit any of eight RGB values. Tab and
  Shift-Tab apply the field and move. Ctrl-S saves. Esc cancels the
  field or closes Preferences. The user-wide `palette.json` sits beside
  `models.json`. Plain appearance hides colors while preserving the choice.
- The UI uses rounded panels, a separate keyboard selection and soft
  hover highlights without underlines. Plain hover uses reverse video.
  Diff search can still underline matches. Approval buttons retain their
  warning background while hovered.
- Drag **▲▼** between Files and the commit panel in Changes. Press **+**
  to grow the panel or **-** to shrink it by one row. More room shows a
  wrapped summary and additional lines of the description. The default
  is six rows. The panel stays hidden below 27 columns or 16 terminal rows.
- Click **Summary** or **Description** in Changes or press **c**. Enter
  moves to Description and adds lines there. Shift-Tab always switches
  fields. Tab switches fields unless completing a trailing prefix. Ctrl-U
  clears the focused field, Esc keeps the draft and Ctrl-S reviews it.
  The optional description follows a blank line in a new Git message.
- Press **z** or click the switch under a patch to change between the
  default **Git diff** and **Color**. Color keeps syntax colors consistent
  across green additions, red removals and charcoal context in Changes,
  History and commit review. In Changes the line numbers of checked edits
  have a blue background. The setting lasts for the session. Plain
  appearance disables the color switch.
- To [commit part of a file](README.md#commit-part-of-a-file), click the
  checkboxes beside +, - or @@. **x** checks the first changed line at or
  below the top of the diff and **X** checks its hunk. Both also uncheck.
  **[-]** marks a path checked by line. Check both sides of a replacement.
  Use c, Ctrl-S and Ctrl-Y to write, review and confirm the commit.
  The draft and AI reviews use the same selected edits.
- For a file with staged and working edits, press **s** to check staged
  lines. The other lines stay staged. Review unstaging the file first to
  pick working lines instead. Use default context and whitespace settings
  for line selection. A changed patch requires a fresh selection.
- The **Changes** and **History** tabs sit side by side above the left
  pane. Click a tab or press **h** to switch between **Files** and **Commits**.
  Resizing the pane keeps the tabs aligned with the list and the worktree
  path above the diff.
- The selected commit's short ID appears beside the branch in History.
  Select a commit with ↑/↓ or j/k. Enter opens
  the file list. Select a file and press Enter to jump to the first edit.
  Home shows the author and message. Esc returns one pane and h returns
  directly to Changes. Clicking rows and scrolling panes also work. See
  [Inspect commit history](README.md#inspect-commit-history).
- History reads a page of up to 500 commits. From Changes, use
  `:history 500` for the next page. The file list and selected patch load in
  the background by full object ID. A merge shows its changes relative to
  the first parent. A file patch is limited to 1 MiB. Changes keeps its own
  draft, checks, selection and patch. No GitHub account is needed.
- With no path, the first launch shows **Welcome to GitHub Desktop TUI**.
  Press o or Ctrl-O to open a folder, l to clone, A for accounts or p for
  preferences. Later launches reopen the last successfully opened worktree,
  even inside another repository. Use `cargo run --locked -- .` to choose
  the current worktree explicitly. A supplied path, `--init` or `--clone`
  takes priority.
- Startup tries only the first saved path and reads fresh Git status.
  If the worktree is missing or Git reports a different root, the welcome
  screen shows the reason and lets the user choose another repository.
  A failed reopen leaves the list intact. With `GDT_NO_RECENTS=1`, a launch
  without a path always starts at Welcome.
- Mouse reporting is on by default. Click menu items, repository and branch
  controls, file checkboxes, draft actions or shortcuts. The wheel scrolls
  the pane under the pointer. Press and release on the same button to confirm.
  Drag away or resize to cancel that press. Set `GDT_NO_MOUSE=1` for native
  terminal text selection.
- Drag either edge of a divider marked **◀▶** to resize the file list or
  split patch. Use `[` and `]` for the list, `{` and `}` for the two revisions,
  and `\` or View → Reset pane sizes for all three defaults. Sizes stay in
  memory across repository switches. Below 78 columns or in accessible
  mode, Tab switches panes. A split diff needs 74 patch columns. See
  [mouse and pane sizes](README.md#mouse-and-pane-sizes).
- The top menu opens with m or F10. Ctrl-O browses folders and recent
  worktrees from Changes or the welcome screen. The app remembers up to
  32 paths on disk unless `GDT_NO_RECENTS=1`. Drafts, checks, aliases,
  groups and background fetch choices stay in memory for this session.
- A opens GitHub accounts. Sign in with a browser through gh, switch
  accounts, sign out locally or pin a repository identity. Uppercase L in
  Accounts lists repositories on the selected host.
- Press l from Changes or Welcome for [Clone repository](COMMANDS.md#clone-repository).
  Choose 1 for the active GitHub.com account, 2 for an HTTPS, SSH or file
  URL, or 3 for a saved or typed Enterprise hostname. Each route offers
  a suggested name, typed paths and a parent folder browser via Tab or
  Ctrl-O. Enter reviews the source and resolved destination. Ctrl-Y starts
  the transfer. Escape goes back or cancels the worker. Check partial
  folders before retrying.
- Space checks a file's full working version. Ctrl-A toggles visible files.
  Press i for the staged versions, including partially staged work. A
  separate temporary index isolates checked commits. After a commit the
  app checks the result before updating only the reviewed index paths.
  If reconciliation stops, inspect history and staged paths before retrying.
- File → Preferences, p, `:preferences` and `:models` open the user-wide
  [model list](README.md#add-a-model). Add with a, edit with e, save with
  Ctrl-S and select a default with Enter. Use d then Ctrl-Y to remove a
  saved entry. The first entry becomes the default. Automatic prioritizes
  Copilot, local Ollama and then the first saved API model. The AI picker
  also accepts p and can prefill an installed Ollama ID with a.
- Leave the URL blank for native Ollama. A Chat Completions server accepts
  a base URL or full endpoint, with HTTP restricted to loopback. Use an
  uppercase environment variable name for an optional bearer key. Only
  its name is stored in the private XDG configuration file. The user-wide
  settings are independent of repository configuration and recent paths.
- Press g in Changes or Ctrl-G in a new draft to choose a model. Ctrl-Y in
  the AI review sends the displayed UTF-8 patch, up to 16 KiB, to the chosen
  provider. Ctrl-Z restores the previous draft. Creating a local commit
  requires a separate Ctrl-S review and Ctrl-Y. The offline `:suggest`
  command uses names and Git status alone.

The [Color mode changes](#color-mode-changes) follow `549da36` locally.
The local tracking ref for `origin/main` is at `561ffab`, which includes
the [palette and UI changes](#palette-and-ui-changes).
The [commit panel resizing changes](#commit-panel-resizing-changes) follow `ae57cc3`.
The [commit editor changes](#commit-editor-changes) follow `4c5610e`.
The [diff and partial commit changes](#diff-and-partial-commit-changes)
follow `779c91d` on main. The [History changes](#history-commits),
[clone changes](#clone-commits) and [startup changes](#startup-commits)
are also included in `561ffab`. Future pushes require a new explicit request.

## Verified on Linux

- On 2026-12-28, all 264 Rust tests (194 library, 1 binary, 2 CLI and 67
  repository) passed in debug and release. Formatting, Clippy with warnings
  denied, debug and locked offline release builds, local Markdown links
  and whitespace checks passed. The terminal suite passed with regular and
  7-byte reads in debug and regular reads in release. One earlier debug run
  timed out on startup. Subsequent full runs passed.
- Release tmux checks used a synthetic TypeScript patch at 128×26 and
  34×10 with Slate, Paper and plain appearance. They covered both diff
  styles, checkboxes, unified and split views, History, cancelling commit
  review, panning and resizing. HEAD, branch, index and file checksums
  stayed unchanged. Renderer tests cover wrapped comments, escaped
  controls, Unicode, tabs and split selection.
- On 2026-12-27, all 258 Rust tests (188 library, 1 binary, 2 CLI and 67
  repository) passed in debug and release with Rust 1.97.1 and Git 2.53.0.
  Formatting, Clippy with warnings denied, the debug build, locked offline
  release build, Markdown link checks and whitespace checks also passed.
- Terminal scenarios covered selecting a preset with the mouse, invalid
  input, pasted hex, cancellation, saving, restart, plain mode and a
  malformed configuration file. The release build passed tmux checks
  at 110×24 and 34×10 in color and plain mode. Hovering menus, tabs,
  checkboxes, rows, dividers and shortcuts kept the selection and left
  the disposable worktree, index and refs unchanged. Two instances
  detected a stale palette save and reloaded the newer colors on reopen.
- The terminal suite exercised both edges of the commit divider, expanded
  description clicks, compact actions, keyboard resizing and reset. A
  release tmux run in plain appearance at 110×24 and 34×16 restored the
  preferred height after a temporary clamp. Branch, index and working
  file checksums stayed unchanged in the disposable repository.
- The full terminal suite passed with normal and 7-byte reads in debug
  and with normal reads in release. Keyboard and mouse commits in
  disposable repositories produced the expected summary, blank line and
  description. Cancelling an amend preserved the original message.
  A release tmux run at 110×24 and 34×10 checked focus, shortcuts, caret
  scrolling and sidebar previews. Esc kept the draft and staged tree.
- The partial commit scenario checks terminal colors,
  selects a hunk by mouse, excludes one line, cancels a review and commits
  a replacement by keyboard. Git showed only the replacement in HEAD, a
  separate file still staged and the extra line still in the worktree.
- Manual tmux checks covered plain appearance and color at 110×24, a split
  release diff at 120×24, the colored commit review and resizing to 34×10
  and 30×10. Cancelling preserved HEAD, branch ref, index and working file
  checksums. All Git writes for tests used disposable repositories.
- Repository tests cover stale checks, patch changes, staged and working
  lines, unrelated staged files, mixed whole-file and line picks, repository
  switches and repeated context after a skipped insertion. TestBackend
  covers empty lines, split pairing, hit targets, History, wrapping and pan.
- Tab tests cover 18 to 100 columns, custom sidebar widths, long paths
  and inactive controls under dialogs. A release tmux check at 110×24
  widened the list twice, switched to History, resized to 34×10 and
  returned to Changes. HEAD, the branch ref, the index and both working
  files kept their original checksums.
- The History tests cover unborn branches, initial and empty commits,
  first-parent merges, names with unusual bytes, renames, deletions,
  binary files, tracking markers, rapid selection changes, narrow layouts
  and isolation from working edits. The full terminal suite passed with
  normal and 7-byte reads in debug and normal reads in release. It exercises
  both tabs, mouse and keyboard navigation, resizing to 34×10, skipped
  commits and returning to checked files and an unfinished draft.
- Manual release tmux checks covered 110×24, 34×10, 20×6 and widening to
  112×24. Enter on a file showed the edit immediately, Home restored the
  details and switching commits showed the original addition. Checksums of
  HEAD, branch ref, index and both working files matched before and after
  browsing in a disposable repository.
- An additional release terminal check with 503 synthetic commits covered
  the end of the first page, `:history 500`, the initial commit and a skip
  past the last result. Selecting a small file after an oversized patch
  showed its diff normally.
- The previous session used GitHub CLI 2.46.0 for the checks below.
- Clone tests use a real local file URL and disposable worktrees. The
  terminal suite verifies the copied commit, retry after a missing source,
  both typed and browsed paths, an occupied destination, keyboard and mouse
  controls, scrolling a long review and disabled approval at 34×10.
  Simulated gh responses cover both hosts, custom host entry when listing
  fails, cancellation during transfer and reopening the prior successful
  clone. Manual terminal inspection covered the URL flow at 110×24 and 34×10.
  No live hosted clone or personal login was used.
- Startup tests cover cancelling the first picker, opening the current
  folder, switching projects, reopening from inside and outside Git,
  changed file previews, explicit paths, disabled history and recovery
  from a missing worktree. A repository test checks a replaced nested
  worktree and a redirected symlink.
- Additional debug and release terminal checks used isolated state and
  disposable repositories. They covered unavailable Git, a non-UTF-8
  linked worktree, a partially staged file, `--init`, a local `--clone`,
  a moved nested repository and oversized history. Browsing preserved
  HEAD, index bytes and the working file. Release tmux checks covered
  Welcome at 90×24, 48×19, 34×10, 32×10 and 20×6, help, and resizing a
  restored repository down to 34 columns and back to 111.
- `python3 tests/terminal.py` passed with normal reads and with
  `GDT_TEST_READ_SIZE=7`. The suite passed against the release build too.
  It covers menu and dialog clicks, scroll offsets, both divider edges,
  size changes with and without a resize signal, a cancelled discard,
  a mouse-confirmed checked commit preserving unrelated staged changes,
  opt-out, handoffs and terminal restoration. Git writes used disposable
  repositories. TestBackend also covers narrow layouts, safe confirmation
  boundaries and clicks in wrapped and multibyte draft text.
- The updated terminal suite adds a model from the welcome menu, reopens it
  after restart, returns to Settings and the draft picker, exercises form
  errors, mouse scrolling, an absent key, simulated generation, undo, edit,
  removal cancellation and confirmation, and an installed ID shortcut.
  TestBackend covers small forms, a 20-entry list, horizontal caret placement
  and disabled removal below 40×8. The Rust tests also cover stale saves,
  duplicate models and settings changed before and during generation.
- Release tmux checks at 112×24 and 34×10 used an isolated configuration
  directory, a synthetic bearer key, a disposable repository and a loopback
  HTTP server. The first review was cancelled. After confirmation, real curl
  sent one request containing the exact checked patch. Unchecked changes
  and the previous draft stayed out. Undo worked and HEAD, the index and
  both files stayed unchanged.
- The debug binary generated editable drafts with an installed local Ollama
  model via both native generation and the Chat Completions API. Switching
  the default and restoring the prior draft worked for the synthetic change.
  No real credentials or externally hosted models were used.
- In the previous session, both builds passed a
  tmux check at 125×23 and 38×9 in a disposable worktree. Mouse events exercised
  menus, a checkbox, both dividers, width reset, caret positioning, quick
  help, `:help` and single-pane navigation. HEAD, index bytes and the
  working file matched their original state after exit.
- Tests used simulated gh responses for account operations, repository
  listing, cloning and Copilot generation. The installed gh lacks
  `gh copilot`. No personal account was used.

## Open decisions and next step

- Palette settings have one Custom slot and no pending design decision.
  Repeat the [color checks](TECHSTACK.md#development-checks) on another
  Unix terminal, especially RGB rendering, Shift-Tab and plain hover.
- Pane sizes remain session preferences. There is no open resizing
  decision. Repeat the [commit field
  checks](TECHSTACK.md#development-checks) on a second Unix terminal,
  including Shift-Tab, a pasted multiline message and a divider drag
  before and after narrowing the window.
- Git diff remains the startup default. [Code colors](src/ui/code.rs) use
  a line-based highlighter. It does not track multiline syntax between
  patch rows. Whether to persist the style across launches is open. Repeat
  the [partial commit and color checks](TECHSTACK.md#development-checks)
  in another Unix terminal, including a checked replacement and a narrow split.
- History loads the log synchronously in 500-commit pages. Older pages
  currently open by command from Changes. Whether to add page controls
  inside History remains open. The next platform check is to repeat the
  [History terminal scenarios](TECHSTACK.md#development-checks) on a
  second Unix platform, including clicking both tabs after resizing.
- The clone browser chooses a parent and keeps the final directory name.
  The new directory must be unused. For the next hosted check, use authorized
  test accounts to verify GitHub.com and Enterprise listing, authentication
  and cloning into disposable folders. Test a private URL through the
  configured credential helper without embedding any credentials.
- Startup restores only the worktree path. No startup decision is pending.
  For the next platform check, repeat the [first-launch and restart
  checks](TECHSTACK.md#development-checks) in a second Unix terminal
  environment with an isolated state directory.
- For the next hosted model check, configure an authorized test endpoint
  and key variable with a disposable XDG configuration. Verify the destination,
  approve only a synthetic patch, check Ctrl-Z and confirm no Git mutations.
  This remains unverified against a live external service.
- Use an authorized test account and a Copilot-capable gh to verify
  browser login, repository listing and a disposable clone. Confirm model
  access and use a synthetic patch for the first hosted draft. Follow
  [GitHub access rules](HOW_TO_IMPLEMENT_FUNCTION.md#local-commits-and-github-access).
  Hosted publication, Enterprise login, PR actions and reruns still need
  separate live verification with authorization for external changes.
- Decide on Windows support before packaging. File previews are capped at
  1 MiB. Some file types and mode changes require whole-file staging.
  Conflict estimates use overlapping paths. Publication warnings depend
  on local tracking refs and settings. Synchronous Git actions may block
  input and a multi-step operation can stop after earlier steps succeeded.
- Recheck branch status, follow the [per-function workflow](HOW_TO_IMPLEMENT_FUNCTION.md)
  and run the [development checks](TECHSTACK.md#development-checks).

## Color mode changes

```text
3f7b408 feat(ui): keep code text consistent across diff backgrounds in Color mode
bfb775a feat(ui): highlight source syntax independently of diff signs in Color mode
63eb250 fix(ui): preserve syntax colors through wrapping and scrolling in diff reviews
36a785a feat(ui): mark checked edits with a blue line number gutter in Color mode
f7c5caf test(ui): verify syntax colors and escaped patch content in Color mode
```

## Palette and UI changes

```text
f229d74 feat(ui): highlight hovered controls without underlining text
d5560ab feat(ui): distinguish shortcut keys from labels in navigation bars
4d88884 fix(ui): show only complete Changes shortcuts and keep notices separate
e0d29dc feat(ui): share rounded slate panels and distinct keyboard focus across views
0e2896c feat(session): retain the user palette across repository and plain mode changes
c1fe17b feat(ui): resolve built-in and custom palette colors for menus and hover
bcfb112 feat(preferences): load saved color palettes on startup
ac807d0 refactor(preferences): share private atomic writes across settings files
dfce559 feat(preferences): save palettes while preserving custom colors and concurrent edits
6b840c4 feat(ui): apply palette roles across panels and honor plain mode in every frame
226d916 feat(preferences): preview valid hex edits without mutating saved colors
497b5a4 feat(preferences): validate typed and pasted hex colors
686bb2f feat(preferences): keep unfinished colors in focus when navigating
204981d feat(preferences): navigate, edit and save palettes from the keyboard
861f23e feat(preferences): expose clickable tabs at standard and compact widths
08a8468 feat(preferences): render editable color swatches with scrolling and mouse focus
0d7d721 feat(preferences): display palette choices with live samples and saved selection
abb8f2b feat(ui): highlight the full keyboard selection across lists and history
987f941 feat(ui): unify repository tabs, switches, prompts and resize controls
feb3616 feat(ui): separate commit actions and match their visible hit areas
54db95c feat(ui): show the chosen palette and color setup on Welcome
f58d871 fix(ui): preserve text contrast on custom and light palette backgrounds
b7b1dd5 fix(ui): keep the diff checkbox cursor free of underlines
2e11c82 fix(preferences): preserve swatch colors under the pointer
ce39b80 feat(preferences): preview toolbar, selection and hover styles alongside edits
9fd7b2b test(preferences): exercise color editing and persistence in a terminal
fcb3d15 docs(ui): explain palette setup in CLI, quick help and the command guide
```

## Commit panel resizing changes

```text
51fec58 feat(ui): wrap commit previews and anchor actions at the panel bottom
039b0a1 feat(layout): retain the commit panel height across window and worktree changes
d3c397d feat(input): resize the Changes commit panel with plus and minus
441ce09 feat(mouse): resize the commit panel vertically from either border
93bd705 fix(ui): limit commit heading clicks to the label and reserve the resize handle
8a507fd feat(ui): add a vertical resize handle above the Changes summary
1a582a1 fix(input): preserve the preferred commit height at the window limit
9ccd297 fix(layout): keep the chosen height when a drag reaches the window limit
```

## Commit editor changes

```text
ff357e1 refactor(commit): share summary and description boundaries with review
45e2f1a feat(commit): restore field focus when opening a draft
2b530ab feat(commit): keep pasted messages in their summary and description fields
6cd347b feat(commit): navigate and edit each message field independently
d0320db feat(commit): focus the clicked draft field even when both are empty
9a99c23 feat(ui): split the commit editor into Summary and Description boxes
1b15cc9 feat(ui): show both commit fields as clickable sidebar previews
d8f0a90 feat(ui): show field navigation and Enter actions in commit shortcuts
```

## Diff and partial commit changes

These 20 local commits follow `779c91d` and precede this handoff.

```text
418a72d feat(input): switch between Git diff and Color with z or View
edd915d feat(ui): fill added and removed rows across Changes and History in Color mode
52aff21 feat(ui): add a clickable diff style switch beneath each patch
3ad75ff feat(git): build a single patch from selected lines across hunks
7e72fc8 feat(git): preview selected lines and whole files in an isolated index
66e93c9 feat(git): commit reviewed lines while preserving the remaining index and working edits
a452a51 fix(ai): limit draft previews to the selected edits
5d2e838 fix(index): block implicit whole-file actions on partial selections
2bb4210 feat(app): bind line checks to their original patch and expire stale selections
6ed4e67 fix(session): restore partial checks without widening them to whole files
cddf376 feat(input): check individual lines with x and whole hunks with X
a882d7f feat(ui): check lines and hunks by mouse in unified and split diffs
d7eb6d5 feat(ui): show partial checks and count the selected lines in the draft
7e643a8 feat(ui): expose line and hunk controls alongside the active patch
a036dd2 feat(ui): carry diff backgrounds through wrapped and panned commit reviews
0f3d42f fix(git): recompute partial hunk positions after skipped edits
46aed05 test(terminal): verify background colors and commit only a checked replacement
c21a002 fix(app): drop line checks when staging removes their source patch
260e3e5 fix(diff): limit line controls to text patches without building a preview edit
1cc9dd4 fix(ui): keep both diff styles reachable in narrow patch panes
```

## History commits

These three local commits moved the tabs above the list after `5c75514`.

```text
20c3643 feat(ui): place Changes and History tabs side by side above the file list
0af05a4 fix(ui): label the file list beneath the Changes tab
86784d8 fix(ui): label the commit list beneath the History tab
```

These 16 local commits follow `cb409d5` and precede `5c75514`.

```text
f6bf878 feat(history): read commit details and literal first-parent file changes
552968b feat(history): preview only the selected file at its committed revision
ba81a00 fix(history): bind log rows to full commit IDs and show first-parent merge patches
674f672 feat(history): load selected commit and file previews off the input thread
58f727c feat(input): navigate history commits, files and diffs without leaving the log
917724e feat(ui): show clickable Changes and History tabs in the repository header
9ee47ed refactor(ui): share patch rendering across views and keep signs visible in compact diffs
65a639a feat(ui): display commit messages and numbered diffs in a scrollable History pane
6695d44 feat(ui): browse highlighted commits and changed files alongside their diffs
eea13c6 feat(input): open History commits and files from their displayed rows
d11a40c feat(input): scroll and pan the History pane under the pointer
724160b fix(history): jump to the first edit on Enter even while the file loads
90f1d9b fix(ui): keep the selected commit ID visible while browsing files
a7ddc6a test(terminal): browse committed patches without changing drafts, index or files
b551507 fix(history): separate tracking status from author and subject text
11ff7e9 feat(ui): surface History in short terminals and explain navigation in help
```

## Clone commits

These 16 local commits follow `b4b4a62` and precede this handoff.

```text
1b9b9b3 feat(clone): validate repository URLs and suggest a destination name
3bf3b8d feat(clone): route reviewed GitHub and Git URLs through the clone worker
8171c08 feat(clone): bind the reviewed source to the background clone
7e89474 feat(clone): filter saved Enterprise hosts and accept typed hostnames
e068c70 feat(clone): load account repositories and Enterprise hosts on demand
89a884c feat(clone): validate pasted sources and isolate destination and folder input
a7a02e3 feat(clone): choose a parent folder without opening or changing repositories
237be62 feat(ui): show a dedicated parent folder picker during cloning
de90936 feat(ui): present three numbered clone sources with clickable rows
42918f2 feat(ui): tailor clone input to URLs, Enterprise hosts and account repositories
675dee2 feat(clone): browse or replace the suggested destination before review
9af05fc feat(ui): share an editable clone destination modal with a Browse button
d14f549 feat(clone): open the account, URL or Enterprise flow from the clone menu
1aa5348 fix(clone): make long sources and destinations scrollable at review
0fe9863 fix(ui): keep clone and folder shortcuts complete on narrow screens
d952656 test(clone): cover retry, custom hosts, transfer cancellation and restart
```

## Startup commits

These six local commits follow `bbb6f40` and precede `b4b4a62`.

```text
17a652b feat(startup): reopen the last repository or welcome first-time users
3a6d2ab fix(repositories): verify a saved worktree root before reading status
fe746c3 feat(welcome): guide first launch with responsive keyboard and mouse actions
e55c2e0 fix(welcome): keep reopening errors and help visible above recent paths
0927570 fix(welcome): fit footer shortcuts and show recovery notices once
444ae70 fix(menu): keep compact welcome shortcuts fully visible and clickable
```

## Model preferences commits

These 28 commits follow `7859543` and precede `bbb6f40`.

```text
ec30a2d feat(ai): validate saved model IDs, API endpoints and key variable names
4a75f58 feat(ai): validate the default model and reject duplicate server entries
87554cc feat(preferences): read bounded model settings from a regular user config file
e96db6e feat(preferences): persist private model settings with stale write protection
2110793 feat(ai): generate editable drafts with an authenticated Chat Completions endpoint
cbb591a feat(preferences): keep model configuration outside worktrees across repository switches
ea6281e feat(ai): review and revalidate saved destinations before sharing a patch
e475f3a feat(ai): combine saved models and discovered Ollama entries without duplicates
51b8034 feat(input): route each saved model selection to a separate patch review
7358270 feat(ui): show saved providers, destinations and default model in the AI picker
940605d feat(ai): preselect the saved default when opening the commit model picker
1371cfc feat(preferences): manage saved models and keep the active picker in sync
9d9df3b feat(preferences): isolate pasted model fields from drafts and reject unsafe input
5f5d833 feat(preferences): edit model fields, choose defaults and confirm removals by keyboard
2662931 feat(input): select preference rows and place the caret in scrolled model fields
a4b2d04 feat(ui): render editable model fields with clickable inputs and save controls
6487820 feat(ui): show AI model preferences with a scrollable list and guarded removal
299e445 feat(preferences): open AI models from File, Settings and the draft picker
718b787 fix(input): scroll saved models without changing fields or the view underneath
61de157 test(terminal): exercise custom model setup, draft generation and removal
d3a40d5 feat(preferences): prefill installed Ollama models from the AI picker
c4c8bb9 fix(ui): keep model actions clickable in narrow preferences windows
cb9d8ed fix(ui): explain empty model fields in compact and plain text layouts
1d6bdf1 fix(ai): accept empty tool lists and reject non-text actions in model replies
1721156 fix(ai): explain when changed model preferences invalidate a send review
33b5c9b fix(ai): explain why late drafts are kept out after model changes
c048528 docs: explain model setup, default selection and reviewed API requests
d64981b fix(preferences): show when Automatic can select a saved API model
```

## Mouse and resize commits

These 40 commits follow `e95a766` and include the mouse and resize handoff.

```text
64b2121 feat(ui): size the Changes panes from a bounded sidebar preference
56bd7fe feat(input): adjust or reset the Changes sidebar from the keyboard
61b8d80 fix(terminal): refresh pane geometry when a resize signal is missed
1eacb85 feat(terminal): capture mouse events and release them during external handoffs
540b224 feat(ui): mark both draggable borders using the rendered pane geometry
58f0f29 feat(input): drag the file and patch divider from either edge with live feedback
5e7e32a feat(menu): open tabs and select menu commands by mouse at any width
6fda8a1 refactor(input): check a file by its visible row and raw path
3b3f2c3 feat(changes): click files, checkboxes, patch modes and the visible selection
9608702 feat(input): scroll the pointed pane, dropdown, picker or review with the wheel
ab71c4d feat(commit): open the editor or AI picker from the visible sidebar controls
8ed9656 feat(ui): activate the displayed footer shortcuts without binding user text
123ba81 feat(input): require a matching mouse press and release for confirmations
f92c8b8 feat(review): place deliberate mouse approval apart from the review shortcut
e4e1724 feat(picker): browse folders and open recent worktrees with a click
ee43094 feat(ai): click a model to review the patch and cancel generation by mouse
5c68c88 feat(clone): select a repository and approve its destination by mouse
951851f feat(accounts): select saved accounts and review sign-in actions with the mouse
a454387 feat(welcome): click launch actions and wrapped recent repository paths
efc6ce9 feat(history): open clicked commits and repository rows after wrapping or panning
de3f42a feat(header): click the worktree, branch or changed count from Changes
68f5334 feat(session): retain the chosen pane width across worktree switches
a7c3278 feat(diff): bound the old and new revision widths independently of the sidebar
0d8fa51 feat(diff): drag the old and new divider without shifting the file pane
2938a17 feat(input): resize split diffs with braces and reset both pane widths
623d10c feat(input): apply and dismiss prompts or clear empty filters by mouse
58ac8dd feat(editor): position the draft caret by grapheme across wrapped and scrolled lines
2906205 feat(ui): underline hovered controls and highlight the active divider
ad805f2 fix(commit): fit the full AI and staging controls at minimum pane width
202af60 feat(changes): check the focused file or clear a filter from the pane footer
764994f perf(input): skip redundant divider redraws at the same width
61922e5 perf(terminal): throttle size checks during continuous mouse movement
73f3e4d test(input): guard pointer gestures through resize and mouse opt-out
e8c6221 feat(help): show mouse and pane controls in compact quick help
559c243 docs(cli): show drag handles, keyboard resizing and mouse opt-out in help
61503f9 feat(menu): reset both pane widths from the View menu
67302ea feat(diff): toggle split views from the patch footer and explain the width limit
0eb1849 fix(diff): keep the split control visible on narrow terminals
e5db44b docs: explain mouse controls, pane resizing and terminal checks
35b102e docs: record mouse and resize checks and local commit report
```

## Desktop workflow commits

These 68 local commits follow `947f798` and include the previous handoff.

```text
5fbf207 feat(git): isolate preview index and object writes
36d458c feat(git): preview checked files from HEAD in a disposable index
177752b feat(git): commit checked snapshots while preserving unrelated staged edits
623b073 feat(commit): review and revalidate only checked working files before commit
714721e feat(input): check individual files or toggle the filtered list for commit
36dc3a9 feat(ui): show file checkboxes and commit scope in Changes and the editor
296b70c refactor(app): open raw repository paths and restore drafts on success
04bbbba feat(repositories): load a bounded list of recent worktree paths
b4bfff7 feat(repositories): persist only recent paths in a private local file
c30c435 feat(repositories): list local folders and recent repositories in the picker
c7ea08e feat(input): navigate folders or paste a path with the open repository shortcut
4b48289 feat(ui): browse recent worktrees and folders in an open repository dialog
6c1e886 feat(ui): welcome users with open and recent repository choices outside Git
fa6fe46 feat(app): launch outside Git and reopen recent repositories across sessions
0e786d0 feat(accounts): extract GitHub identities without retaining CLI diagnostics
1db908a fix(accounts): isolate browser sign-in from shell token and debug overrides
7eaad00 feat(accounts): check saved GitHub identities on demand through gh
cfb40a7 feat(accounts): validate explicit login, switch and logout targets
1af4387 refactor(terminal): share interactive handoff and restoration for sign-in
d88e606 feat(accounts): sign in via the browser and support local-only sign-out
c629031 feat(accounts): manage browser login and named accounts without a worktree
2311b17 feat(ui): show GitHub accounts, browser sign-in and scoped confirmations
2742841 feat(menu): route desktop menu choices through normal shortcuts and reviews
dd4c53b feat(ui): draw a responsive top menu bar with keyboard dropdowns
ebaeb13 feat(ai): bound provider output and cancel subprocess groups safely
7e611d3 feat(ai): offer installed Ollama text models and exclude cloud aliases
1b8cc3d feat(ai): pin Ollama requests to loopback with private standard input
246ecce feat(ai): discover local model choices with a bounded cancellable request
458aab1 feat(ai): validate generated drafts and reject unsafe or invented trailers
d92444b feat(ai): generate an editable message with a verified local Ollama model
50f76f7 feat(ai): request Copilot drafts through gh with isolated attachments
fe91875 fix(git): restrict preview indexes and objects to the current user
bd87479 feat(ai): review provider and exact checked or staged patch before generation
64c28f4 feat(ai): recheck accepted patches before starting generation off the UI thread
9358d75 feat(ai): preserve old drafts and reject cancelled or stale generation results
d77398a feat(input): choose Copilot or a local model from Commit or the draft editor
5a26603 feat(ui): display AI provider choices and cancellable generation progress
1f612da test(terminal): preserve split UTF-8 and escape sequences across PTY reads
79e6391 feat(ui): distinguish AI send consent from commit confirmation in the editor
960a703 fix(menu): clear underlying shortcut hints when a dropdown is open
8c4777d fix(selection): drop stale checks without falling back to the Git index
c58693e fix(repositories): restore checked paths with their draft on the same branch tip
08d58fd fix(selection): do not stage or discard the cursor row after unchecking all files
0e66768 fix(app): retain checked paths after account and clipboard operations
1c162c7 feat(ui): show commit target, inclusion mode, draft and AI actions in Changes
d5f353d refactor(clone): report numeric progress to the terminal without raw output
59cb36b feat(repositories): validate GitHub owner and repository names for cloning
730aa91 feat(github): list repositories for the stored account without a worktree
8f028bf feat(clone): bind account clones to the reviewed GitHub host and saved login
40fb365 feat(clone): resolve new destinations without overwriting paths or links
65cded6 feat(clone): filter account repositories or choose an explicit owner and name
1600005 feat(clone): revalidate reviewed destinations and clone in a cancellable worker
06530d0 feat(clone): open completed clones exactly once and respect late cancellation
3470c47 feat(input): clone from File or Accounts after reviewing source and destination
8fdd7a2 feat(ui): choose a GitHub repository and review its clone location before opening
e40c2b0 fix(commit): reject checks that would reset a path absent from the preview
05ca338 fix(commit): warn about replacing staged versions and preserve them on hook failure
4e45d7d fix(input): keep worktree-only editors closed on the welcome screen
581adfb fix(ai): call out changes hidden by the current filter before sending
0a51b6d fix(review): pan long lines to inspect the complete patch before approval
cba7bd4 fix(commit): base offline summaries on checked files when selected
c81ab95 feat(ai): detect gh copilot locally and preselect an installed model when absent
3344864 fix(accounts): accept managed logins for repository-specific GitHub identities
ea3b5c7 feat(repositories): open the selected result directly from recent repositories
58bc8b4 docs(cli): show repository, account and draft shortcuts in startup help
3c27cdb fix(commit): verify the committed tree and branch before reconciling checked paths
69d23e0 docs: explain the desktop menu, accounts, checked commits and private AI reviews
e95a766 docs: record desktop workflow verification and local commit report
```

## Earlier implementation

These 64 local commits follow `44be445` and include the previous handoff.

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
947f798 Record verified implementation, local commit report and hosted coverage limits
```
