# Coding conventions

Apply these conventions to the Rust application described in [CODEBASE.md](CODEBASE.md).

## Rust

- Format with rustfmt. Use `snake_case` for modules, functions, and variables,
  `UpperCamelCase` for types and enum variants, and `SCREAMING_SNAKE_CASE` for constants.
- Keep items private by default. Use `pub(crate)` for internal boundaries and
  expose a small public API for the binary and integration tests.
- Represent distinct states with enums. For example, use a `DiffKind` with
  `Staged` and `Unstaged` variants for a patch request. A file can have both
  kinds of changes, so keep its index and worktree statuses independently.
- Return `Result` for fallible work. Add the failed operation and useful context.
  Avoid `unwrap()` and `expect()` on user input, terminal events, and Git output.

## Git and paths

- Set the worktree on each command with `Command::current_dir`. Pass arguments
  individually. Use `--literal-pathspecs` and the `--` separator for selected paths
  as shown in [TECHSTACK.md](TECHSTACK.md#git-read-operations).
- Keep paths as `PathBuf` or `OsString` across command boundaries. Parse status
  as bytes and split records on NUL. Read the extra original path for rename
  and copy entries. Preserve spaces, newlines, and leading dashes.
- Keep raw paths separate from display text. Escape control characters in paths,
  patches, and diagnostics before rendering. Never pass a display label back to Git.
- Check the exit status before parsing. Distinguish a missing executable, an
  invalid worktree, and an empty successful result. Surface actionable errors
  without printing secrets or dumping raw stderr into the terminal.
- Refresh from Git after a write. On failure, preserve the user's commit draft
  and report which operation failed. Never silently retry a write.

## Terminal behavior

- Translate keys into actions in one place. Use the same bindings for help and
  the footer. Give a focused dialog or text field priority over global shortcuts.
- Record mouse targets from the same rectangles and cell widths used for drawing.
  Share the keyboard action and review path. Never bind a shortcut based on
  repository data, editable text or a notice. Ignore stale targets on resize.
- Keep updates testable without a terminal. Render from state without spawning
  processes or reading the filesystem. Ignore stale worker responses.
- Handle narrow and short windows explicitly. Keep the focused pane and the
  way to exit visible. Use symbols or text alongside color for status.
- Restore the cursor, raw mode, mouse reporting, bracketed paste and alternate
  screen on normal exit, errors and panic unwinding. Release capture before
  handing the terminal to an external tool. Print fatal diagnostics after cleanup.

## Testing

Put unit tests next to the logic and cross-module tests under `tests/`. Name tests
after the behavior they protect, such as `refresh_preserves_selected_path`.

| Change | Cases to cover |
| --- | --- |
| Status parsing | Unborn branch, detached HEAD, mixed changes, untracked paths, renames, conflicts |
| Git commands | Disposable repository, literal path characters, staged versus unstaged patch, failure exit |
| App state | Empty selection, rapid navigation, stale result, selection after refresh |
| Rendering | Narrow viewport, long paths, loading and error states, visible focus |
| Mouse | Click boundaries, wheel focus, both divider edges, wrapped rows, modal isolation and cancelled confirmations |

Create fixtures locally with an isolated Git configuration and test identity.
Avoid network access and dependencies on a developer's Git settings. For a bug
fix, reproduce the failure in a focused test before changing behavior.
Run the relevant [development checks](TECHSTACK.md#development-checks).
