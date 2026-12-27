# GitHub Desktop TUI

A keyboard-driven Git client with mouse support for Unix terminals.
Open a repository, inspect changes, choose files and write a commit message.
Local Git workflows work offline. GitHub accounts and AI drafts are optional.

## Run

Install stable Rust and Git. From this project, run the app with Cargo.

```sh
cargo run --locked
cargo run --locked -- .
cargo run --locked -- /path/to/worktree
```

To run it from any folder, use `cargo install --locked --path .` and then
`github-desktop-tui`. On first launch, press **o** on the welcome screen
to open a local repository or **l** to clone one. Later launches without
a path reopen the last repository you viewed, even from another folder.
If that repository is unavailable, the welcome screen lets you choose
another one.

Pass a path to choose a different worktree. Use `github-desktop-tui .` to
open the repository containing the current directory.

## Start here

Click a menu at the top or press **m** or **F10**. Use the arrows to move,
Enter to choose and Escape to go back. You can also use Alt and the first
letter of a menu when your terminal passes that combination through.

| Key | Action |
| --- | --- |
| `o` or Ctrl-O | **Open repository** from recent paths, browse local folders or paste a path. |
| `A` | **GitHub accounts** for browser sign-in, switching and local sign-out. |
| `l` | **Clone repository** from a GitHub account, URL or GitHub Enterprise. |
| Space / Ctrl-A | Check one changed file / toggle all files visible in the filter. |
| `x` / `X` | Check a [line or hunk for a partial commit](#commit-part-of-a-file). |
| `z` | Switch between **Git diff** and **Color** backgrounds. |
| `i` | Return to committing the staged versions in the Git index. |
| `c` / `g` | Write a commit message / generate an editable AI draft. |
| `p` | Open **Preferences** for [AI models](#add-a-model). Press **Tab** for [Color palette](#choose-a-color-palette). |
| `h` / `b` | Switch between [History and Changes](#inspect-commit-history) / list branches. |
| `?` / `:help` | Show keyboard and mouse controls / open the [command guide](COMMANDS.md) with Enter. |
| `q` | Exit from Changes or the welcome screen. |

### Choose a color palette

Press **p** or open **File → Preferences**. Click **Color palette** or
press **Tab** from the AI model list. You can do this from Welcome
before opening a repository.

1. Use **↑/↓**, **1–5** or a click to preview **Slate** (default blue),
   **Forest** (green), **Dusk** (violet), **Paper** (light) or **Custom**.
   **Enter** saves the selected palette. **Esc** closes without saving.
2. To customize a preset, preview it and press **e**. On wide screens you
   can also click a color. Select **Custom** first to edit your existing
   colors. There is one Custom slot.
3. Type or paste a hex value such as `#38BDF8`. **Tab** and **Shift-Tab**
   apply the current edit and move between Panel, Toolbar, Text, Muted text,
   Accent, Selection, Hover and Border. **Ctrl-U** clears the input.
   **Esc** cancels the current field. **Enter** applies it to the preview.
4. **Ctrl-S** saves the palette and any custom edits. **Esc** returns to
   the app. Selecting another preset later keeps your saved Custom colors.

These settings apply across repositories and launches. The app stores
them in `$XDG_CONFIG_HOME/github-desktop-tui/palette.json` or
`~/.config/github-desktop-tui/palette.json`. Plain mode hides colors while
keeping the hex editor available. Labels with low contrast use black or
white for readability. The saved colors and swatches keep the entered values.

### Inspect commit history

Click the **History** tab next to **Changes** above the file list, press
**h**, or choose **View → Commit history**. Select a commit with ↑/↓ or j/k.
On wide screens the changed files and the first file's diff appear alongside
the log. The header shows the selected commit ID. An ↑ beside a commit means
it is absent from the local remote-tracking refs.

1. Press **Enter** to focus the changed files. Move up or down to preview a file.
2. Press **Enter** again to jump to its first edit. Scroll with ↑/↓ or Page Up
   and Page Down. Use ←/→ for long lines and **Home** for the commit message.
3. Press **Esc** to go back one pane or **h** to return directly to Changes.
   Your draft, checks and working file selection stay in place.

Clicking a commit or file also opens it. The wheel scrolls the pane under
the pointer. In a narrow or short terminal, or in accessible mode, **Tab**
cycles through one pane at a time. Merge diffs use the first parent. File
previews are limited to 1 MiB. For older commits, enter `:history 500`
from Changes. See the [history commands](COMMANDS.md#history-and-branches).

### Mouse and pane sizes

Hover over a control to see its clickable area. A soft highlight
follows the pointer without underlining text or changing the selection.
Plain mode uses reverse video. Confirmation buttons keep their warning
style until pressed.

Click a filename to preview its patch. Click its checkbox to include the
full working file, or the checkbox beside **Files** to toggle visible
files. Scroll the pane under the pointer. Click the repository name to
open another worktree, the branch to list branches or the change count
to refresh.

| Action | Mouse | Keyboard |
| --- | --- | --- |
| Resize the file list and patch | Drag **◀▶** or either edge of the divider. | `[` / `]` |
| Switch between Git diff and Color | Click **Color** or **Git diff** below the patch in Changes or History. | `z` |
| Compare revisions side by side | Click **Split** at the bottom of the patch. | `v` |
| Resize the old and new sides | Drag the divider inside the split patch. | `{` / `}` |
| Resize the commit panel below Changes | Drag **▲▼** above the summary. | `-` / `+` |
| Restore all pane sizes | **View → Reset pane sizes** | `\` |

**Git diff** uses colored text by default. Press **z** for **Color**.
It keeps code colors consistent on charcoal context lines, green additions
and red removals. A blue strip behind line numbers marks the edits you
checked in Changes. Both modes show + and - signs.
The commit review follows the same setting. If your shell sets `NO_COLOR`,
run `env -u NO_COLOR cargo run --locked -- .` for one color session. A
configured `desktop.appearance` setting takes priority.
The diff style and pane sizes last for the session. Below 78 columns, or in
accessible mode, use Tab to switch panes or click a file and **← Files** to
go back. A split diff appears once the patch has at least 74 columns.

Mouse reporting is on by default in supporting terminals. To keep native
text selection, launch with `GDT_NO_MOUSE=1 cargo run --locked`.

### Open or clone

The repository picker shows the current folder above the path field. Type
a path, use `~/`, or navigate with the arrows. Right browses inside a folder,
Left goes up, and Tab switches between recent paths and folders. Enter opens
a worktree or browses a directory. A failed open keeps the previous worktree.

Install [GitHub CLI](https://cli.github.com/) for GitHub access. In Accounts,
choose GitHub.com or GitHub Enterprise, review the host and press Ctrl-Y.
Follow the [browser sign-in prompts](https://cli.github.com/manual/gh_auth_login)
in the terminal. GitHub CLI manages credentials and can fall back to a
plain-text file if the system credential store is unavailable.

Press **l** from Welcome or Changes, or choose **File → Clone repository**.
Click a source, press its number or select it with the arrows and Enter.

| Key | Source | What to enter |
| --- | --- | --- |
| `1` | GitHub account | Filter the active GitHub.com account's repositories or enter `OWNER/REPO`. |
| `2` | URL | Paste an HTTPS, SSH or local `file:///` URL. Omit credentials, query strings and fragments. |
| `3` | GitHub Enterprise | Select a saved host or type a hostname such as `github.example.com`. Then choose a repository or enter `OWNER/REPO`. |

All three options open **Clone destination**. Keep the suggested name
or type a new name, relative path or absolute path. Click
**Browse** or press Tab or Ctrl-O to choose the parent. Enter a folder,
then select **Use this folder**. For example, choosing `~/work` as the parent
and `project` as the name creates `~/work/project`. The parent must exist
and the new folder must be unused.

Press Enter to review the full source and destination. Scroll with the
arrows or mouse wheel. **Ctrl-Y** starts the clone and opens the new worktree
on success. Escape goes back or cancels an active transfer. Check for a
partial folder before retrying. In Accounts, uppercase `L` goes straight to
the active account's repositories on the selected host.

## Commit part of a file

1. Open **Changes** and select a text file. Click the boxes beside the
   lines you want, or the box next to `@@` for the whole hunk. To replace
   a line, include both the red deletion and the green addition.
2. With the keyboard, press **Tab** to focus the diff. Scroll with ↑/↓ or
   j/k. **x** toggles the first changed line in view, marked **›**.
   **X** toggles its hunk. You can also check whole files with Space.
3. **[-]** marks a file included by line. Check the count above **Files**.
   Press **c**, write a message, then **Ctrl-S** to review the exact patch.
   **Ctrl-Y** commits the selection. Esc cancels the review and keeps the
   draft. Unchecked changes stay in the working tree or index.

Use the default context and whitespace settings for line checks. If the file
has both staged and working edits, press **s** to pick staged lines. To pick
working lines in that file, review unstaging it first. Use whole files for
binary data, deletions of entire files, renames, links and mode changes.

## Commit selected files

1. Click a row or select it with arrows or `j` and `k`. The two status columns
   show the **index** and **working tree**. A dot means unchanged. `M M` means both
   have edits. Press `s` to compare patches and `r` after an external edit.
2. Press **Space** on each file to include. **[x]** includes its full working
   version, including unstaged edits. Other staged files stay staged.
   Use `/` to filter and Ctrl-A to toggle the visible rows.
3. For partial staging, press **i**. **[S]** marks the staged versions that
   will be committed. Use `a` or `u` to review staging or unstaging, or
   scroll a hunk header to the top and run `:stage hunk`.
4. Press **c** or click **Summary** or **Description** in the sidebar.
   Write a one-line summary. Press **Enter** for the optional description
   and **Enter** again for each new line. **Shift-Tab** switches fields.
   The editor adds a blank line between the two when you include a description.
   Click **AI draft** or press **g** in Changes to generate a message.
   Press **Ctrl-S** to review the target branch, message and patch.
   Check warnings for hidden paths or replaced staged versions.
5. Press **Ctrl-Y** or click the yellow confirmation button to create the
   local commit. Dragging off the button cancels the click. Escape cancels
   the review and keeps the draft. Press `h` to inspect the result.

### Generate an AI draft

Press **g** in Changes or **Ctrl-G** in a new commit draft. Choose a provider
and press Enter to review the exact diff. Check the filenames, context and
added or deleted lines for sensitive information. **Ctrl-Y sends that patch**
to the chosen provider. The app never sends the existing draft. It accepts
UTF-8 text patches up to 16 KiB. Select fewer files or stage a smaller hunk
for larger changes.

- **GitHub Copilot** uses [gh copilot](https://cli.github.com/manual/gh_copilot)
  and the saved GitHub.com sign-in. Use a recent GitHub CLI with Copilot
  support and an account with [Copilot access](https://docs.github.com/en/copilot/how-tos/copilot-cli/set-up-copilot-cli/authenticate-copilot-cli).
  The first request may download Copilot CLI and consume AI allowance.
- **Ollama** uses `curl` and an installed text model served on
  `127.0.0.1:11434`. Start [Ollama](https://docs.ollama.com/) and check
  `ollama list`. The app verifies that the selected local model is installed
  before sending the patch.
- **Your own model** can run locally or on a trusted server with a
  [Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create/)
  endpoint. See [Add a model](#add-a-model) for setup.
- **Offline filename suggestion** is available with `:suggest`. It uses
  filenames and Git status without calling a model.

Escape stops waiting for an AI draft. It cannot recall data already sent.
A failed, cancelled or outdated response leaves the existing draft alone.
Review and edit a successful result, or press Ctrl-Z to restore the prior
text. Creating a commit requires a separate Ctrl-S review and Ctrl-Y.

### Add a model

Open **File → Preferences** or press **p** on the welcome screen, in
Changes, in Repository → Settings or in the AI picker. Settings apply
across repositories. You can configure models without signing in to GitHub.

1. Click **Add model** or press **a**. Enter your provider's exact **Model ID**.
   To reuse an installed Ollama ID, highlight it in the **g** picker and press
   **a** there.
2. Press **Tab** to move between fields. For native Ollama, leave **API URL**
   and **API key variable** blank. For a compatible API, use a base URL such
   as `http://localhost:1234/v1` or the full URL ending in `/chat/completions`.
   Use HTTPS for remote servers. Omit credentials, query strings and fragments.
3. If the server requires a bearer key, set it in your environment before
   launching the app. Enter only the variable name, such as `MODEL_API_KEY`.
   Never paste a secret into Preferences. Leave this field blank for a
   server that needs no key.
4. Press **Ctrl-S** to save. The first model becomes the default. To change
   it, select a row and press **Enter**. **Automatic** preselects Copilot,
   then a detected local Ollama model, then the first saved API model when
   the earlier options are unavailable.
   Use **e** to edit or **d** then **Ctrl-Y** to remove
   an entry. Removal leaves installed models and server data alone.
5. Press **Esc** to return. Open **g** or **Ctrl-G**, verify the model,
   destination and patch, then press **Ctrl-Y** to request a draft.

Model preferences are saved in `$XDG_CONFIG_HOME/github-desktop-tui/models.json`
or `~/.config/github-desktop-tui/models.json`. The file stores model IDs,
endpoints, key variable names and the default selection. Saving sends no
request to the configured server. Both Ollama and compatible APIs use `curl`.

## Repository setup from the shell

```sh
github-desktop-tui --init my-project --readme --rust-ignore --mit
github-desktop-tui --clone OWNER/REPO new-directory
```

Both commands require a new folder. Review generated files, including the
year and copyright holder placeholders in the MIT template. The clone
command also accepts a GitHub URL, an absolute local path or a local file
URL. Press q during a command-line transfer to cancel.

## Scope and safety

- Open trusted repositories. Git hooks, filters and configured tools can
  run with your permissions. Never paste credentials into commands.
- Reviews expire when their inputs change. Multi-step operations can stop
  partway through. If a commit was created but the index needs review,
  inspect history and staged paths before doing anything else.
- Discard permanently removes selected unstaged edits and untracked files.
  A branch rewrite can affect collaborators.
- The app keeps the last 32 paths in a private file under
  `$XDG_STATE_HOME/github-desktop-tui/repositories` or
  `~/.local/state/github-desktop-tui/repositories`. Set `GDT_NO_RECENTS=1`
  to skip reading and writing that file and start at the welcome screen
  when you omit the path. Drafts, checks, aliases, groups
  and background fetch choices stay in memory for the session.
- Live hosted workflows still need verification with an authorized account.
  See [verification notes](HANDOFF.md), the [project map](CODEBASE.md),
  [development checks](TECHSTACK.md#development-checks) and
  [feature checklist](TODO.md).
