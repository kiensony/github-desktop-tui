# Project map

The Rust binary starts in Changes or the welcome screen. See [README.md](README.md) for
setup, [COMMANDS.md](COMMANDS.md) for controls and [TODO.md](TODO.md) for
feature coverage. [HANDOFF.md](HANDOFF.md) records verification limits.

## Runtime

| Location | Purpose |
| --- | --- |
| [src/main.rs](src/main.rs) | CLI, terminal lifecycle, patch and fetch workers, dispatch |
| [src/setup.rs](src/setup.rs) | Create repositories, validate clone URLs and run Git or gh transfers into unused paths |
| [src/lib.rs](src/lib.rs) | Modules shared by binary and tests |
| [src/app.rs](src/app.rs) | Selection, filters, requests and shared state |
| [Session state](src/app/session.rs) | Recent paths, checked files, repository drafts and preferences |
| [Local picker](src/app/picker.rs) | Raw worktree paths and directory listing |
| [Clone dialog](src/app/clone.rs) | Source pages, Enterprise host and repository lookups, destination checks, progress and cancellation |
| [Fetch worker](src/app/fetch.rs) | Background fetch opt-in and scheduling |
| [Image comparison](src/app/image.rs) | Bounded before and after thumbnails |
| [Drafts](src/app/suggestions.rs) | Local suggestions, completion and application of fresh AI results |
| [AI worker](src/ai.rs) | Model detection, provider requests, output validation and cancellation |
| [Saved models](src/ai/models.rs) and [Chat Completions](src/ai/chat.rs) | Validate destinations, persist preferences and send reviewed requests through curl |
| [Model preferences](src/app/models.rs) | Add, edit, remove and select a default across repositories |
| [Color palettes](src/app/palette.rs) and [editor](src/ui/palette.rs) | Presets, live preview, hex input and custom swatches |
| [Preference files](src/preferences.rs) | Shared directory lock, stale edit check and private atomic replacement |
| [Preference keys](src/input/preferences.rs) and [tabs](src/ui/preferences.rs) | Model and palette navigation, editing, paste, mouse targets and removal confirmation |
| [src/input.rs](src/input.rs) | Terminal capture, keyboard bindings, divider shortcuts and modal focus |
| [Mouse](src/input/mouse.rs) | Clicks, hover, drag, scrolling, caret placement and confirmation presses |
| [Menu](src/input/menu.rs) and [clone controls](src/input/clone.rs) | Shortcut routing and review transitions |
| [Picker](src/ui/picker.rs) and [clone view](src/ui/clone.rs) | Folder navigation, source choices, shared destination dialog and scrollable clone review |
| [Accounts](src/ui/accounts.rs) and [model picker](src/ui/ai.rs) | Authentication and message-generation screens |
| [src/ui.rs](src/ui.rs) | Ratatui layout, interactive regions, escaping, numbered and paired patches |
| [Code colors](src/ui/code.rs) | Line-local syntax highlighting and horizontal clipping in Color mode |
| [Theme](src/ui/theme.rs) | Shared panel frames, focus colors, hover highlights and shortcut bar styles |
| [Welcome](src/ui/welcome.rs) and [Changes](src/ui/files.rs) | Recent paths, file rows, checkboxes and list scrolling |
| [History](src/ui/history.rs) and [navigation](src/input/history.rs) | Commit selection, changed files and scrollable per-file diffs |
| [Editor](src/ui/editor.rs) and [draft keys](src/input/editor.rs) | Summary and Description boxes, field navigation and grapheme-aware click targets |
| [Reviews](src/ui/review.rs) | Wrapped review and repository rows |
| [src/git/mod.rs](src/git/mod.rs) | Git process boundary and worktree discovery |
| [src/git/status.rs](src/git/status.rs) | NUL-delimited porcelain v2 parser |
| [src/git/diff.rs](src/git/diff.rs) | File patches and line or hunk selection |
| [Commit reads](src/git/history.rs) and [History state](src/app/history.rs) | First-parent file lists and background previews by full object ID |
| [Checked commits](src/git/selection.rs) | Temporary indexes, object isolation and path reconciliation |
| [src/github.rs](src/github.rs) | Optional GitHub CLI process boundary |
| [GitHub accounts](src/github/accounts.rs) | Saved identities, login, account switching and local logout |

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
| [AI review](src/workflow/ai.rs) | Provider consent, scope and exact patch |
| [history.rs](src/workflow/history.rs) | Read-only views, reorder and squash |
| [refs.rs](src/workflow/refs.rs) | Branches, tags and stashes |
| [integration.rs](src/workflow/integration.rs) | History operations and conflict recovery |
| [worktree.rs](src/workflow/worktree.rs) | Linked worktree lifecycle |
| [remote.rs](src/workflow/remote.rs) | Transport, leases, tracking and background fetch opt-in |
| [github.rs](src/workflow/github.rs) | GitHub account, publication, PR and checks |
| [external.rs](src/workflow/external.rs) | Editor, shell, login, file manager, clipboard |
| [settings.rs](src/workflow/settings.rs) | Git configuration, diagnostics and LFS |

## Changes and navigation

An explicit path takes priority at startup. With no path, the app opens
the first entry in the recent list. If the list is empty, disabled or
unreadable, or the last worktree cannot open, it shows the welcome screen.
The welcome picker starts in the supplied directory or the current folder.
Opening a worktree moves its root to the front of the list. For saved paths,
Git's reported root must still match before the app reads status. This
prevents a missing nested worktree from silently opening its parent.

The [clone menu](COMMANDS.md#clone-repository) starts without a lookup.
Each account or Enterprise page owns its background query. Returning to
the menu drops the handle so a late result cannot populate a different page.
The destination dialog stores the chosen source separately from filters.
Its folder picker browses directories without opening worktrees or saving
recent paths. Confirmation resolves the path again before starting the
clone worker. Only a successful, uncancelled clone requests a worktree open.

Status is read when a worktree opens and on refresh. Selection is matched
by raw path.
A patch request includes the repository, file, side, options and generation.
A worker skips queued obsolete requests. The app ignores responses that no
longer match. Rendering never runs Git. Per-repository session settings are
independent of the Git index.

The **Changes** and **History** tabs sit above the left pane. In a two-pane
layout, `render_header` uses the sidebar width to size both tabs and their
clickable areas. The worktree path begins above the diff.

History keeps Changes intact. Its read-only review holds a page of up to
500 commits with NUL-separated fields. The log cursor selects a full object
ID. `App::poll_history` loads the commit message and changed paths, then the
selected file's patch. It permits one pending read per open view, ignores
obsolete results and drops the handle on exit. Both sides of a rename stay
as raw paths. History and Changes share the numbered patch renderer and keep
separate scroll positions.

`App::diff_style` controls the session's Git diff or Color presentation
independently of layout. Color draws code on charcoal, green or red according
to the hunk line. Syntax colors depend only on the source text. The renderer
scans from the start of each displayed line so panning preserves colors
inside strings and comments. Reviews fill the full width of wrapped rows
before drawing the same syntax colors. Plain appearance keeps the signs
and checkboxes.

`render_with_mouse` records clickable rectangles as it draws each frame.
The last matching rectangle wins. Menus and prompts block the controls
under them. The hover highlight is drawn after the menu and leaves keyboard
focus in place. The shortcut bar emphasizes keys with a visible mouse target.
Clicks use the same actions as keyboard shortcuts. Approval
requires pressing and releasing on the same confirmation button.
Changing the viewport cancels a pending press or drag.

`App::palette` holds the saved colors across worktree switches.
The [Color palette tab](README.md#choose-a-color-palette) edits a copy.
A complete hex value changes the preview immediately. Only a successful
`Workflow::SavePalette` updates the saved choice. Closing the tab drops
its draft. Model settings use a separate file.

The renderer reserves indexed colors 248–255 for the eight palette roles
in `COLOR_LABELS` order. After drawing hover, `theme::apply` maps those
roles to RGB once per frame. It keeps literal image, patch and swatch RGB
values intact. For text with less than 3:1 contrast on a palette background
it chooses black or white. Plain mode clears all foreground and background
colors and uses reverse video for hover.

`App::sidebar_width` and `App::revision_width` clamp session preferences
to the available columns. The file list starts at 35% and needs 27 columns,
leaving at least 32 for the patch. A split patch starts at half width and
keeps at least 28 columns on each side.

`App::commit_height` fits the commit panel below the file list when the
sidebar has at least 27 columns and 12 rows. It starts at six rows, with
a minimum of five and space for at least three files. Extra rows wrap
the summary and show more description lines. Keyboard and mouse resizing
share `App::set_commit_height`. Temporary window changes preserve all three
preferences. See the [control guide](COMMANDS.md#mouse-and-pane-sizes).

## Checked commits and message generation

The editor, sidebar and review share one message in `App::draft`.
`App::draft_fields` reads its single-line summary and multiline description.
Focus is separate from the byte offset so users can switch between two
empty fields without editing the message. Typing the first description
text adds a blank line after the summary. Keyboard edits stay inside the
active field. A click carries both the field and the absolute byte offset.

Space checks a whole working file. The line and hunk controls restrict a
checked path to specific rows in its original patch. `App::partial` keeps
the patch, side and offsets for those paths in memory. Both halves of a
split diff map to the original rows. An empty checked set blocks a commit
until the user makes a selection or switches to the index.

A checked preview starts from HEAD in a temporary index with a private object
directory. Whole files use Git add. For a partial file the app compares
the current patch with the original, rebuilds only selected hunks and applies
them to this index. Hunk positions account for skipped changes. The AI
draft review uses the same selection. Confirmation rebuilds and compares
the selection. Git commits through a separate index and runs configured
hooks. Before updating the approved paths, the app checks the branch,
parent, committed tree and original index entries. When the user selects
staged lines, the app keeps the original index entry so the rest of that
file stays staged. If a check fails after a commit, the app asks the user
to inspect the resulting state.

The AI picker combines Copilot, user preferences and discovered local Ollama
models. Saved choices live in a user configuration file outside Git settings.
The first entry becomes the default. Automatic selection prefers Copilot,
then a detected local model, then a saved Chat Completions endpoint.

AI generation is a separate review. For a saved model, the app resolves
the numbered entry and displays its ID, destination and any key variable name.
It recomputes the review before dispatch and on return. Cancellation or a
changed model or patch preserves the previous draft. The worker reads a
bearer key only for the chosen endpoint. Applying a result opens the editor.

## Tests and contributor guides

- Unit tests beside production code cover parsers, state, input and TestBackend.
- [Repository tests](tests/repository.rs) exercise disposable worktrees and
  local transport. [CLI tests](tests/cli.rs) verify startup errors.
- [Terminal scenarios](tests/terminal.py) use a pseudo-terminal, SGR mouse
  reports, actual Git and test-only gh and curl substitutes for GitHub and AI.
- [Technology and checks](TECHSTACK.md), [conventions](CODING_CONVENTION.md)
  and [function commits](HOW_TO_IMPLEMENT_FUNCTION.md) describe development.
  See [AGENTS.md](AGENTS.md) for repository instructions.
