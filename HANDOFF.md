# 2026-12-17 · GitHub Desktop TUI handoff

## Current state

The Rust 2024 binary runs on Unix terminals. Launch with `cargo run --locked`
or `cargo run --locked -- PATH`. See the [README](README.md),
[command guide](COMMANDS.md) and [project map](CODEBASE.md). The guide also
opens with `:help` and Enter. All 113 [checklist entries](TODO.md) have
implementations. Hosted verification is still pending.

- The top menu opens with m or F10. Ctrl-O browses folders and recent
  worktrees from Changes or the welcome screen. The app remembers up to
  32 paths on disk unless `GDT_NO_RECENTS=1`. Drafts, checks, aliases,
  groups and background fetch choices stay in memory for this session.
- A opens GitHub accounts. Sign in with a browser through gh, switch
  accounts, sign out locally or pin a repository identity. Press l from
  Changes or the welcome screen to choose a repository to clone. Review
  the source and destination before confirming.
- Space checks a file's full working version. Ctrl-A toggles visible files.
  Press i for the staged versions, including partially staged work. A
  separate temporary index isolates checked commits. After a commit the
  app checks the result before updating only the reviewed index paths.
  If reconciliation stops, inspect history and staged paths before retrying.
- Press g in Changes or Ctrl-G in a new draft to choose a model. Ctrl-Y in
  the AI review sends the displayed UTF-8 patch, up to 16 KiB, to the chosen
  provider. Ctrl-Z restores the previous draft. Creating a local commit
  requires a separate Ctrl-S review and Ctrl-Y. The offline `:suggest`
  command uses names and Git status alone.

All commits are local on main. The original remote-tracking branch was
already marked gone. The untracked `.agents/` directory remains separate.
Nothing was pushed.

## Verified on Linux

- Rust 1.97.1, Git 2.53.0 and GitHub CLI 2.46.0. Formatting, Clippy with
  warnings denied, 121 Rust tests (66 library, 2 CLI, 53 Git integration),
  locked offline debug and release builds, documentation links and
  whitespace checks passed.
- `python3 tests/terminal.py` passed with regular reads and with
  `GDT_TEST_READ_SIZE=7`. The suite also passed against the release build.
  It covers startup, recent folders, paste, menus, resize, clean and dirty
  worktrees, partial staging, reviews, cancellation, hook failures, drafts
  and terminal restoration. Git mutations ran in disposable repositories.
- Both debug and release tmux runs used a real local Ollama model
  (`qwen3.5:4b`) with synthetic changes at 108×22 and resized to 38×9.
  Generating a draft left HEAD, index bytes and the working file unchanged.
  Confirming the commit included only the checked file and left an unrelated
  file staged. Opening the picker, resizing, navigating and exiting worked.
- Simulated gh responses exercised browser handoff, switching, sign-out,
  repository listing, clone and Copilot. No personal account was used.
  Installed gh supports switch and local sign-out but lacks `gh copilot`.
  The app shows that provider as unavailable with this CLI.

## Open decisions and next step

- Next, use an authorized test account and a Copilot-capable gh to verify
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

## Desktop workflow commits

These 67 local commits follow `947f798`. The handoff commit itself is
reported separately.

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
