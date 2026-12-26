use super::*;

#[derive(Default)]
pub struct Menu {
    pub column: usize,
    pub row: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum MenuAction {
    Global(char),
    Shortcut(char),
    Control(char),
    Command(&'static str),
    Prompt(&'static str),
}

use MenuAction::*;
type Item = (&'static str, &'static str, MenuAction);
pub(crate) const MENUS: &[(&str, &[Item])] = &[
    (
        "File",
        &[
            ("Open repository…", "Ctrl-O", Global('o')),
            ("Clone repository…", "l", Global('l')),
            ("Recent repositories", ":repos", Command("repos")),
            ("Open in editor", "", Command("editor")),
            ("Show in file manager", "", Command("folder")),
            ("Open shell", "", Command("shell")),
            ("Preferences…", "p", Global('p')),
            ("Quit", "q", Global('q')),
        ],
    ),
    (
        "View",
        &[
            ("Commit history", "h", Shortcut('h')),
            ("Filter changes…", "/", Shortcut('/')),
            ("Find in patch…", "f", Shortcut('f')),
            ("Staged / working patch", "s", Shortcut('s')),
            ("Split patch", "v", Shortcut('v')),
            ("Ignore whitespace", "w", Shortcut('w')),
            ("Full context", "e", Shortcut('e')),
            ("Reset pane widths", "\\", Shortcut('\\')),
            ("Color / Git diff", "z", Shortcut('z')),
        ],
    ),
    (
        "Repository",
        &[
            ("Refresh", "r", Shortcut('r')),
            ("View on GitHub", "", Command("github")),
            ("Pull requests", "", Command("prs")),
            ("Fetch remote…", "", Prompt("fetch ")),
            ("Pull", "", Command("pull")),
            ("Push to remote…", "", Prompt("push ")),
            ("Remotes", "", Command("remotes")),
            ("Settings", "", Command("settings")),
        ],
    ),
    (
        "Branch",
        &[
            ("Branches", "b", Shortcut('b')),
            ("New branch…", "", Prompt("new ")),
            ("Switch branch…", "", Prompt("switch ")),
            ("Compare…", "", Prompt("compare ")),
            ("Merge into current…", "", Prompt("merge ")),
            ("Stash changes…", "", Prompt("stash ")),
            ("Stashes", "", Command("stashes")),
            ("Worktrees", "", Command("worktrees")),
        ],
    ),
    (
        "Commit",
        &[
            ("Write message…", "c", Shortcut('c')),
            ("Generate with AI…", "g", Shortcut('g')),
            ("Check file", "Space", Shortcut(' ')),
            ("Toggle visible files", "Ctrl-A", Control('a')),
            ("Use staged changes", "i", Shortcut('i')),
            ("Stage", "a", Shortcut('a')),
            ("Unstage", "u", Shortcut('u')),
            ("Amend last commit…", "C", Shortcut('C')),
            ("Undo last commit", "", Command("undo")),
            ("Check changed line", "x", Shortcut('x')),
            ("Check hunk", "X", Shortcut('X')),
        ],
    ),
    (
        "Account",
        &[
            ("GitHub accounts…", "A", Global('A')),
            ("Check current identity", "", Command("whoami")),
            ("Clone repository…", "l", Global('l')),
        ],
    ),
    (
        "Help",
        &[
            ("Keyboard and mouse", "?", Global('?')),
            ("Command guide", ":help", Command("help")),
            ("Diagnostics", "", Command("diagnostics")),
        ],
    ),
];

/// Translate a menu choice back into the normal key / command pipeline
/// so every action keeps its regular review and confirmation behavior.
pub fn menu_event(app: &mut App, event: KeyEvent) -> Option<KeyEvent> {
    if app.model_preferences.is_some()
        || app.clone_dialog.is_some()
        || app.chooser.is_some()
        || app.generating.is_some()
        || app.accounts.is_some()
        || app.picker.is_some()
        || app.composing
        || app.editing.is_some()
        || app.command.is_some()
        || app.help
        || app.review.is_some()
    {
        return Some(event);
    }
    if event.modifiers.contains(KeyModifiers::ALT)
        && let Char(c) = event.code
        && let Some(column) = MENUS
            .iter()
            .position(|(name, _)| name.starts_with(c.to_ascii_uppercase()))
    {
        app.menu = Some(Menu { column, row: 0 });
        return None;
    }
    if app.menu.is_none() {
        if matches!(event.code, F(10) | Char('m')) {
            app.menu = Some(Menu::default());
            app.notice.clear();
            return None;
        }
        return Some(event);
    }
    let menu = app.menu.as_mut()?;
    let (_, items) = MENUS.get(menu.column)?;
    match event.code {
        Esc | F(10) | Char('q' | 'm') => app.menu = None,
        Left | Right | Tab | BackTab => {
            let by = if matches!(event.code, Left | BackTab) {
                MENUS.len() - 1
            } else {
                1
            };
            menu.column = (menu.column + by) % MENUS.len();
            menu.row = 0;
        }
        Up | Char('k') => menu.row = (menu.row + items.len() - 1) % items.len(),
        Down | Char('j') => menu.row = (menu.row + 1) % items.len(),
        Home => menu.row = 0,
        End => menu.row = items.len() - 1,
        Enter | Char(' ') => {
            let (_, _, action) = *items.get(menu.row)?;
            if app.status.is_none() && !matches!(action, Global(_)) {
                app.notice = "Open a repository first.".into();
                return None;
            }
            app.menu = None;
            app.notice.clear();
            return match action {
                Global(c) | Shortcut(c) => Some(KeyEvent::from(Char(c))),
                Control(c) => Some(KeyEvent::new(Char(c), KeyModifiers::CONTROL)),
                Prompt(cmd) => {
                    app.command = Some(cmd.into());
                    None
                }
                Command(cmd) => {
                    app.command = Some(cmd.into());
                    Some(KeyEvent::from(Enter))
                }
            };
        }
        _ => {}
    }
    None
}
